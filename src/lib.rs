//! 惊变一百天 —— 按 Zombie Apocalypses 1.3.11 规则还原：阶段进化、血月、尸潮、感染、医疗物品与自定义丧尸。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use horizon_core::nbt::Compound;
use mod_api::{
    ActiveEffect, BlockEntityDrawContext, BlockShapeKind, BlockUpdateFlags, ClientHost, Command,
    CommandArgumentValue, CommandSource, CubeFace, EntityRef, EntityRenderer, EntityRenderState,
    EntityTickPostEvent, EquipmentSlot, FinalizeSpawnEvent, Flow, GameRuleValue, GuiRenderPostEvent,
    HostBlockStates, RegisterEntityRenderersEvent, Hand, Host, HostSide, Hooks, IPayloadContext, Identifier,
    InteractionResult, ItemDrop, ItemPart, ItemStack, LevelRandomHost, LevelRef, LivingDropsEvent,
    LivingEntityUseItemFinishEvent, LivingIncomingDamageEvent, LivingRef, MobSpawnPlacementCheckEvent,
    PayloadCodec, PayloadId, PlayerRef, PotionBrewPreEvent, RegisterCommandsEvent, Registrar,
    RegistrationContext, RunModCommandEvent, ServerHost, ServerStoppedEvent, ServerTickEvent,
    ServerTickPhase, SettingSpec, SpawnCheck, SpawnReason, Text, ToClient, UseOnEvent,
};

const HUD_CHANNEL: &str = "zombie_apocalypse:hud";
const INFECTION_ID: &str = "zombie_apocalypse:infection";

static RNG: AtomicU64 = AtomicU64::new(0x2E5A_43D2_9B17_1C0B);
static SERVER_TICK: AtomicU64 = AtomicU64::new(0);
static HUD_TOKEN: Mutex<Option<ToClient<HudState>>> = Mutex::new(None);
static HUD: Mutex<Option<HudState>> = Mutex::new(None);

#[derive(Clone, Debug, PayloadCodec)]
struct HudState {
    active: bool,
    day: i32,
    stage: i32,
    stage_name: String,
    moon_name: String,
    moon_night: bool,
    infected_secs: i32,
    horde_active: bool,
}

impl HudState {
    fn inactive() -> Self {
        Self {
            active: false,
            day: 1,
            stage: 1,
            stage_name: String::new(),
            moon_name: String::new(),
            moon_night: false,
            infected_secs: 0,
            horde_active: false,
        }
    }
}

struct Horde {
    active: bool,
    timer: i64,
    next_day: i64,
    warned: bool,
    ids: Vec<u32>,
    next_announce: i64,
    next_refill: i64,
    target: i32,
}

impl Horde {
    fn new() -> Self {
        Self {
            active: false,
            timer: 0,
            next_day: 45,
            warned: false,
            ids: Vec::new(),
            next_announce: 0,
            next_refill: 0,
            target: 0,
        }
    }
    fn info(&self) -> String {
        if self.active {
            format!("进行中（剩余 {} 只，约 {} 秒）", self.ids.len(), self.timer / 20)
        } else {
            format!("第 {} 天", self.next_day)
        }
    }
}

#[derive(Clone)]
struct ZombieCache {
    stage: i32,
    moon: i32,
    hp_bonus: f32,
}

struct Runtime {
    last_day_announce: i64,
    last_warn_night: i64,
    last_moon_apply: i64,
    last_day_horde_warn: i64,
    horde: Horde,
    zombies: HashMap<u32, ZombieCache>,
    break_prog: HashMap<u32, ([i32; 3], i32)>,
    place_cd: HashMap<u32, u64>,
    jump_cd: HashMap<u32, u64>,
    infection_hits: HashMap<u128, u32>,
    infection_warned: HashSet<u128>,
    zombie_worms_boost: HashSet<u32>,
    pending_clones: Vec<(String, [f64; 3], SpawnReason)>,
    seen_projectiles: HashSet<u32>,
    player_entities: HashMap<u32, u128>,
    zombie_ids: HashSet<u32>,
    pending_infect: Vec<u128>,
    infected: HashSet<u128>,
}

impl Runtime {
    fn new() -> Self {
        Self {
            last_day_announce: 0,
            last_warn_night: 0,
            last_moon_apply: 0,
            last_day_horde_warn: 0,
            horde: Horde::new(),
            zombies: HashMap::new(),
            break_prog: HashMap::new(),
            place_cd: HashMap::new(),
            jump_cd: HashMap::new(),
            infection_hits: HashMap::new(),
            infection_warned: HashSet::new(),
            zombie_worms_boost: HashSet::new(),
            pending_clones: Vec::new(),
            seen_projectiles: HashSet::new(),
            player_entities: HashMap::new(),
            zombie_ids: HashSet::new(),
            pending_infect: Vec::new(),
            infected: HashSet::new(),
        }
    }
}

static RUNTIME: LazyLock<Mutex<Runtime>> = LazyLock::new(|| Mutex::new(Runtime::new()));

// ─────────────────────────── 基础工具 ───────────────────────────

fn rand_u32() -> u32 {
    let mut x = RNG.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (x ^ (x >> 31)) as u32
}

fn rand_range(lo: i32, hi: i32) -> i32 {
    if hi <= lo {
        lo
    } else {
        lo + (rand_u32() % (hi - lo + 1) as u32) as i32
    }
}

fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("minecraft:").unwrap_or(kind)
}

fn is_zombie_kind(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:husk"
            | "minecraft:drowned"
            | "minecraft:zombie_villager"
            | "zombie_apocalypse:zombie_001"
            | "zombie_apocalypse:zombie_002"
            | "zombie_apocalypse:zombie_003"
            | "zombie_apocalypse:zombie_004"
    )
}

fn is_infector(kind: &str) -> bool {
    matches!(
        kind,
        "minecraft:zombie"
            | "minecraft:husk"
            | "minecraft:drowned"
            | "minecraft:zombie_villager"
            | "zombie_apocalypse:zombie_001"
            | "zombie_apocalypse:zombie_002"
            | "zombie_apocalypse:zombie_003"
            | "zombie_apocalypse:zombie_004"
            | "zombie_apocalypse:zombie_worms"
    )
}

fn is_custom_kind(kind: &str) -> bool {
    matches!(
        kind,
        "zombie_apocalypse:zombie_worms"
            | "zombie_apocalypse:zombie_001"
            | "zombie_apocalypse:zombie_002"
            | "zombie_apocalypse:zombie_003"
            | "zombie_apocalypse:zombie_004"
    )
}

fn is_monster_kind(kind: &str) -> bool {
    let k = short_kind(kind);
    matches!(
        k,
        "zombie" | "husk" | "drowned" | "zombie_villager" | "creeper" | "skeleton" | "stray"
            | "bogged" | "spider" | "cave_spider" | "enderman" | "witch" | "slime"
            | "magma_cube" | "silverfish" | "endermite" | "phantom" | "pillager" | "vindicator"
            | "evoker" | "illusioner" | "ravager" | "guardian" | "elder_guardian"
            | "wither_skeleton" | "wither" | "blaze" | "ghast" | "piglin" | "piglin_brute"
            | "zombified_piglin" | "hoglin" | "zoglin" | "breeze" | "creaking" | "giant"
            | "vex" | "warden"
    ) || kind.starts_with("zombie_apocalypse:zombie")
}

fn day_from_time(day_time: i64) -> i64 {
    day_time.div_euclid(24000) + 1
}

fn tick_of_day(day_time: i64) -> i64 {
    day_time.rem_euclid(24000)
}

fn is_night(day_time: i64) -> bool {
    tick_of_day(day_time) >= 13000
}

fn stage_for_day(day: i64) -> i32 {
    let d = day.clamp(1, 100);
    ((d - 1) / 10 + 1) as i32
}

fn stage_name(stage: i32) -> &'static str {
    match stage {
        1 => "初期感染者",
        2 => "发光尸群",
        3 => "迅捷尸群",
        4 => "拆墙者",
        5 => "强化血肉",
        6 => "筑墙尸群",
        7 => "破城者",
        8 => "疾风尸潮",
        9 => "狂暴尸潮",
        _ => "完全体",
    }
}

fn stage_desc(stage: i32) -> &'static str {
    match stage {
        1 => "丧尸还很普通",
        2 => "丧尸开始发光",
        3 => "丧尸移动速度提升",
        4 => "丧尸会慢慢拆毁方块",
        5 => "丧尸最大生命提升 20",
        6 => "丧尸会放置圆石墙",
        7 => "丧尸快速拆块并能高跳",
        8 => "丧尸速度再次提升",
        9 => "丧尸攻击伤害提升 2",
        _ => "丧尸进入完全体阶段",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Moon {
    Blood,
    Yellow,
    Green,
    Blue,
}

impl Moon {
    fn code(self) -> i32 {
        match self {
            Self::Blood => 1,
            Self::Yellow => 2,
            Self::Green => 3,
            Self::Blue => 4,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Blood => "赤月",
            Self::Yellow => "黄月",
            Self::Green => "绿月",
            Self::Blue => "蓝月",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            Self::Blood => "丧尸生命 ×1.5、伤害 ×1.4、速度 ×1.15",
            Self::Yellow => "丧尸生命 ×0.6、伤害 ×0.5、速度 ×0.85",
            Self::Green => "玩家获得幸运",
            Self::Blue => "玩家获得夜视",
        }
    }
}

struct JavaRng {
    seed: i64,
}

impl JavaRng {
    fn new(seed: i64) -> Self {
        Self {
            seed: (seed ^ 0x5DEECE_66D) & ((1i64 << 48) - 1),
        }
    }
    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = (self.seed.wrapping_mul(0x5DEECE_66D).wrapping_add(0xB)) & ((1i64 << 48) - 1);
        (self.seed >> (48 - bits)) as i32
    }
    fn next_int(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            return 0;
        }
        if (bound & (bound - 1)) == 0 {
            return ((bound as i64).wrapping_mul(self.next_bits(31) as i64) >> 31) as i32;
        }
        loop {
            let bits = self.next_bits(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }
}

fn moon_for_day(world_seed: i64, day: i64) -> Option<Moon> {
    if day < 1 {
        return None;
    }
    let mut cursor = 0i64;
    let mut step = 0i64;
    let mut rng = JavaRng::new(world_seed ^ 0x4D4F_4F4E);
    loop {
        cursor += 8 + rng.next_int(3) as i64;
        step += 1;
        if cursor == day {
            let mut color_rng = JavaRng::new(world_seed ^ step.wrapping_mul(999_331));
            return Some(match color_rng.next_int(4) {
                0 => Moon::Blood,
                1 => Moon::Yellow,
                2 => Moon::Green,
                _ => Moon::Blue,
            });
        }
        if cursor > day || step > 100_000 {
            return None;
        }
    }
}

fn item_stack(host: &dyn Host, id: &str) -> Option<ItemStack> {
    let identifier = Identifier::parse(id).ok()?;
    let key = host.item_key(&identifier)?;
    ItemStack::new(key, 1)
}

fn item_id(host: &dyn Host, stack: &ItemStack) -> String {
    stack.item().id(host)
}

fn add_effect(host: &mut dyn ServerHost, living: LivingRef, effect_id: &str, ticks: i32, amplifier: i32, show_icon: bool) {
    if let Some(key) = host.effect_key(effect_id) {
        let effect = ActiveEffect::new(key, ticks, amplifier, true, false, show_icon);
        let _ = living.add_effect(host, &effect);
    }
}

fn has_effect(host: &dyn Host, living: LivingRef, effect_id: &str) -> bool {
    host.effect_key(effect_id)
        .and_then(|key| living.effect(host, key))
        .is_some()
}

fn remove_effect(host: &mut dyn ServerHost, living: LivingRef, effect_id: &str) {
    if let Some(key) = host.effect_key(effect_id) {
        let _ = living.remove_effect(host, key);
    }
}

fn entity_kind(host: &dyn Host, entity: EntityRef) -> Option<String> {
    entity.kind(host).map(|k| k.id(host))
}

fn player_of_entity(host: &dyn ServerHost, entity_id: i32) -> Option<PlayerRef> {
    let eid = u32::try_from(entity_id).ok()?;
    host.players()
        .server_players()
        .into_iter()
        .find(|p| p.entity().id() == eid)
}

fn same_dimension(p: &PlayerRef, host: &dyn Host, dimension: &str) -> bool {
    p.dimension(host)
        .map(|d| d.to_string() == dimension)
        .unwrap_or(false)
}

fn mob_griefing(host: &dyn ServerHost, level: LevelRef) -> bool {
    matches!(
        level.game_rule(host, "mobGriefing"),
        Ok(Some(GameRuleValue::Bool(true)))
    )
}

fn block_id(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> Option<String> {
    let state = level.block_state(host, pos)?;
    Some(state.block().id(host))
}

fn collision_height(host: &dyn ServerHost, level: LevelRef, state: mod_api::BlockState, pos: [i32; 3]) -> f64 {
    level.block_shape(host, state, pos, BlockShapeKind::Collision)
        .map(|boxes| boxes.iter().map(|b| b[4]).fold(0.0_f64, f64::max))
        .unwrap_or(0.0)
}

fn block_collides(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    level.block_shape(host, state, pos, BlockShapeKind::Collision)
        .map(|b| !b.is_empty())
        .unwrap_or(false)
}

fn is_true_wall(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(state) = level.block_state(host, pos) else {
        return false;
    };
    let id = state.block().id(host);
    if matches!(id.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air") {
        return false;
    }
    if let Some(key) = host.block_key(&id) {
        if host.block_in_tag(key, "minecraft:leaves").unwrap_or(false) {
            return false;
        }
    }
    if collision_height(host, level, state, pos) < 0.9 {
        return false;
    }
    let hardness = host.block_states().destroy_speed(state).unwrap_or(-1.0);
    (0.0..=5.0).contains(&hardness)
}

fn zombie_stats(stage: i32, moon_night: bool, moon: Option<Moon>) -> (f64, f64, f64) {
    let mut hp = if stage >= 5 { 40.0 } else { 20.0 };
    let mut dmg = if stage >= 9 { 5.0 } else { 3.0 };
    let mut spd = 0.23;
    if stage >= 3 {
        spd += 0.05;
    }
    if stage >= 8 {
        spd += 0.07;
    }
    if moon_night {
        match moon {
            Some(Moon::Blood) => {
                hp *= 1.5;
                dmg *= 1.4;
                spd *= 1.15;
            }
            Some(Moon::Yellow) => {
                hp *= 0.6;
                dmg *= 0.5;
                spd *= 0.85;
            }
            _ => {}
        }
    }
    (hp, dmg, spd)
}

// ─────────────────────────── 物品部件：药瓶装水 ───────────────────────────

#[derive(Clone)]
struct VialPart;

#[mod_api::horizon_part]
impl ItemPart for VialPart {
    fn use_on(&self, side: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else {
            return None;
        };
        if event.hand != Hand::Main {
            return None;
        }
        let level = host.player(event.player)?.level(host)?;
        let id = block_id(host, level, event.pos)?;
        let ok = matches!(
            id.as_str(),
            "minecraft:water" | "minecraft:flowing_water" | "minecraft:water_cauldron"
        );
        if !ok {
            return None;
        }
        let player = host.player(event.player)?;
        let slot = player.selected_slot(host)? as u32;
        let stack = item_stack(host, "zombie_apocalypse:medicine_vials_water")?;
        let _ = player.set_inventory_slot(host, slot, Some(stack));
        Some(InteractionResult::SuccessServer)
    }
}

// ─────────────────────────── 自定义实体渲染器 ───────────────────────────

#[derive(Clone, Copy)]
enum CustomMob {
    Worms,
    Zombie001,
    Zombie002,
    Zombie003,
    Zombie004,
}

struct CustomMobRenderer(CustomMob);

impl CustomMobRenderer {
    fn tex(&self) -> &'static str {
        match self.0 {
            CustomMob::Worms => "zombie_apocalypse:entity/zombie_worms",
            CustomMob::Zombie001 => "zombie_apocalypse:entity/zombie001",
            CustomMob::Zombie002 => "zombie_apocalypse:entity/zombie002",
            CustomMob::Zombie003 => "zombie_apocalypse:entity/zombie003",
            CustomMob::Zombie004 => "zombie_apocalypse:entity/zombie004",
        }
    }

    fn box_part(&self, draw: &mut dyn BlockEntityDrawContext, from: [f32; 3], to: [f32; 3], uv: [f32; 4]) {
        let tex = self.tex();
        // cube 的坐标单位是 1/16 格（模型元素 texel），UV 整张图 0..16
        let scale = |p: [f32; 3]| [p[0] * 16.0, p[1] * 16.0, p[2] * 16.0];
        let face = CubeFace::new(tex).with_uv([uv[0] * 4.0, uv[1] * 4.0, uv[2] * 4.0, uv[3] * 4.0]);
        let faces = [Some(face); 6];
        let _ = draw.cube(scale(from), scale(to), faces, 0xFFFF_FFFF);
    }
}

impl EntityRenderer for CustomMobRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0, 0.0, 0.0]);
        match self.0 {
            CustomMob::Zombie001 => {
                // 无头驼背人形：腿、前倾躯干、垂臂、骨刺
                self.box_part(draw, [-0.24, 0.0, -0.12], [-0.04, 0.78, 0.12], [0.0, 0.0, 1.0, 2.0]);
                self.box_part(draw, [0.04, 0.0, -0.12], [0.24, 0.78, 0.12], [1.0, 0.0, 2.0, 2.0]);
                self.box_part(draw, [-0.25, 0.62, 0.02], [0.25, 1.26, 0.52], [0.0, 0.0, 2.0, 2.0]);
                self.box_part(draw, [-0.42, 0.66, 0.26], [-0.27, 1.12, 0.46], [2.0, 0.0, 3.0, 1.5]);
                self.box_part(draw, [0.27, 0.66, 0.26], [0.42, 1.12, 0.46], [2.0, 0.0, 3.0, 1.5]);
                self.box_part(draw, [-0.28, 1.12, 0.40], [-0.16, 1.38, 0.52], [0.0, 2.0, 0.6, 3.0]);
                self.box_part(draw, [0.16, 1.12, 0.40], [0.28, 1.38, 0.52], [0.0, 2.0, 0.6, 3.0]);
                self.box_part(draw, [-0.10, 1.24, 0.26], [0.10, 1.46, 0.46], [0.0, 2.0, 0.8, 3.2]);
            }
            CustomMob::Zombie002 => {
                // 大头跳跃丧尸
                self.box_part(draw, [-0.16, 0.0, -0.12], [-0.02, 0.62, 0.12], [0.0, 0.0, 0.8, 1.6]);
                self.box_part(draw, [0.02, 0.0, -0.12], [0.16, 0.62, 0.12], [0.0, 0.0, 0.8, 1.6]);
                self.box_part(draw, [-0.2, 0.5, -0.2], [0.2, 0.9, 0.2], [0.0, 1.0, 1.5, 2.0]);
                self.box_part(draw, [-0.42, 0.78, -0.38], [0.42, 1.5, 0.38], [0.0, 0.0, 2.0, 2.0]);
                self.box_part(draw, [-0.5, 1.0, -0.22], [-0.4, 1.28, 0.14], [0.0, 2.0, 0.5, 3.0]);
                self.box_part(draw, [0.4, 1.0, -0.22], [0.5, 1.28, 0.14], [0.0, 2.0, 0.5, 3.0]);
            }
            CustomMob::Zombie003 | CustomMob::Zombie004 => {
                // 多肢体瘦高怪：瘦长腿、窄躯干、四条前伸肢体、头与骨刺
                self.box_part(draw, [-0.20, 0.0, -0.10], [-0.04, 1.05, 0.10], [0.0, 0.0, 0.7, 2.0]);
                self.box_part(draw, [0.04, 0.0, -0.10], [0.20, 1.05, 0.10], [0.0, 0.0, 0.7, 2.0]);
                self.box_part(draw, [-0.24, 0.95, -0.12], [0.24, 1.62, 0.16], [0.0, 1.0, 1.6, 2.2]);
                self.box_part(draw, [-0.40, 1.05, 0.06], [-0.26, 1.55, 0.26], [0.0, 0.0, 0.6, 1.4]);
                self.box_part(draw, [0.26, 1.05, 0.06], [0.40, 1.55, 0.26], [0.0, 0.0, 0.6, 1.4]);
                self.box_part(draw, [-0.36, 0.62, 0.10], [-0.24, 1.05, 0.26], [0.0, 0.0, 0.5, 1.2]);
                self.box_part(draw, [0.24, 0.62, 0.10], [0.36, 1.05, 0.26], [0.0, 0.0, 0.5, 1.2]);
                self.box_part(draw, [-0.32, 1.66, -0.28], [0.32, 2.30, 0.28], [0.0, 0.0, 1.8, 1.8]);
                self.box_part(draw, [-0.12, 2.18, 0.10], [0.12, 2.46, 0.26], [0.0, 2.0, 0.8, 2.8]);
            }
            CustomMob::Worms => {
                let wiggle = (entity.age * 0.35).sin() * 0.06;
                self.box_part(draw, [-0.16, 0.02, 0.12 + wiggle], [0.16, 0.26, 0.42 + wiggle], [0.0, 0.0, 1.0, 1.0]);
                self.box_part(draw, [-0.13, 0.04, -0.12 + wiggle], [0.13, 0.24, 0.12 + wiggle], [0.0, 0.0, 0.8, 0.8]);
                self.box_part(draw, [-0.10, 0.05, -0.34 + wiggle], [0.10, 0.22, -0.12 + wiggle], [0.0, 0.0, 0.6, 0.6]);
                self.box_part(draw, [-0.08, 0.06, -0.52 + wiggle], [0.08, 0.20, -0.34 + wiggle], [0.0, 0.0, 0.4, 0.4]);
            }
        }
        Ok(())
    }
}

// ─────────────────────────── Mod Hooks ───────────────────────────

#[derive(Default)]
struct ZombieApocalypse;

#[mod_api::horizon_mod]
impl Hooks for ZombieApocalypse {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = registrar.register_setting(SettingSpec::toggle("show_hud", "显示惊变状态", true));

        let item = registrar.item_key("zombie_apocalypse:medicine_vials");
        registrar.item_part(item, VialPart);

        let mut payloads = registrar.payload_handlers();
        let mut view = payloads.registrar("1").optional();
        let token = view.play_to_client_typed(
            PayloadId(HUD_CHANNEL.to_owned()),
            |value: HudState, _cx: &mut dyn IPayloadContext| {
                *HUD.lock().unwrap() = Some(value);
                Ok(())
            },
        );
        *HUD_TOKEN.lock().unwrap() = Some(token);
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new("jibian info"));
        event.commands.push(Command::new("jibian setday <day:integer>"));
    }

    fn register_entity_renderers(
        &self,
        _context: &RegistrationContext,
        event: &mut RegisterEntityRenderersEvent<'_>,
    ) {
        event.renderers.register(
            "zombie_apocalypse:zombie_worms".to_owned(),
            Arc::new(CustomMobRenderer(CustomMob::Worms)),
        );
        event.renderers.register(
            "zombie_apocalypse:zombie_001".to_owned(),
            Arc::new(CustomMobRenderer(CustomMob::Zombie001)),
        );
        event.renderers.register(
            "zombie_apocalypse:zombie_002".to_owned(),
            Arc::new(CustomMobRenderer(CustomMob::Zombie002)),
        );
        event.renderers.register(
            "zombie_apocalypse:zombie_003".to_owned(),
            Arc::new(CustomMobRenderer(CustomMob::Zombie003)),
        );
        event.renderers.register(
            "zombie_apocalypse:zombie_004".to_owned(),
            Arc::new(CustomMobRenderer(CustomMob::Zombie004)),
        );
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        let literals = &event.command.literals;
        if literals.first().map(String::as_str) != Some("jibian") {
            return Flow::Continue;
        }
        let sub = literals.get(1).map(String::as_str).unwrap_or("");
        let player = match event.source {
            CommandSource::Player { player, .. } => *player,
            _ => {
                let _ = host.commands().feedback(Text::literal("请在游戏内以玩家身份执行 /jibian。"));
                return Flow::Cancel;
            }
        };
        let Some(level) = player.level(host) else {
            let _ = host.commands().feedback(Text::literal("无法读取当前世界时间。"));
            return Flow::Cancel;
        };
        let Some(day_time) = level.day_time(host) else {
            let _ = host.commands().feedback(Text::literal("无法读取当前世界时间。"));
            return Flow::Cancel;
        };
        let day = day_from_time(day_time);
        let stage = stage_for_day(day);
        let seed = level.seed(host).unwrap_or(0);
        let moon = moon_for_day(seed, day);
        match sub {
            "info" => {
                let msg = format!(
                    "惊变一百天：第 {} 天，阶段 {}「{}」：{}｜{}｜下次尸潮：{}",
                    day,
                    stage,
                    stage_name(stage),
                    stage_desc(stage),
                    moon.map(|m| format!("今晚{}（{}）", m.name(), m.desc()))
                        .unwrap_or_else(|| "今晚无特殊月亮".to_owned()),
                    RUNTIME.lock().unwrap().horde.info()
                );
                let _ = host.commands().feedback(Text::literal(msg));
            }
            "setday" => {
                let Some(CommandArgumentValue::Integer(target_day)) = event.command.argument("day") else {
                    let _ = host.commands().feedback(Text::literal("用法：/jibian setday <天数>"));
                    return Flow::Cancel;
                };
                if player.permission_level(host).unwrap_or(0) < 2 {
                    let _ = host.commands().feedback(Text::literal("需要管理员权限才能修改天数。"));
                    return Flow::Cancel;
                }
                let target = i64::from((*target_day).clamp(1, 100_000));
                let new_time = (target - 1) * 24000 + tick_of_day(day_time);
                if level.set_clock_time(host, new_time) {
                    let _ = host.commands().feedback(Text::literal(format!(
                        "已将世界日期设为第 {} 天（阶段「{}」）。",
                        target,
                        stage_name(stage_for_day(target))
                    )));
                } else {
                    let _ = host.commands().feedback(Text::literal("修改天数失败：当前维度没有可设置的主时钟。"));
                }
            }
            _ => {
                let _ = host.commands().feedback(Text::literal("用法：/jibian info 或 /jibian setday <天数>"));
            }
        }
        Flow::Cancel
    }

    fn mob_spawn_placement_check(&self, host: &dyn Host, event: &mut MobSpawnPlacementCheckEvent<'_>) {
        if !matches!(event.reason, SpawnReason::Natural) {
            return;
        }
        if !is_monster_kind(event.kind) {
            return;
        }
        let short = short_kind(event.kind);
        if short == "creeper" {
            return;
        }
        let time = event.level.day_time(host).unwrap_or(0);
        let day = day_from_time(time);
        if matches!(short, "zombie" | "zombie_worms" | "zombie_001" | "zombie_002") {
            if day <= 1 {
                *event.result = SpawnCheck::Fail;
                return;
            }
            if short == "zombie_002" && tick_of_day(time) < 12000 && (rand_u32() & 0xFFFF) < 32768 {
                *event.result = SpawnCheck::Fail;
                return;
            }
            *event.result = SpawnCheck::Succeed;
            return;
        }
        *event.result = SpawnCheck::Fail;
    }

    fn finalize_spawn(&self, _host: &dyn Host, event: &mut FinalizeSpawnEvent<'_>) -> Flow {
        if event.spawn_cancelled {
            return Flow::Continue;
        }
        if !matches!(event.reason, SpawnReason::Natural | SpawnReason::Structure) {
            return Flow::Continue;
        }
        if !is_zombie_kind(event.kind) {
            return Flow::Continue;
        }
        let mut rt = RUNTIME.lock().unwrap();
        if rt.pending_clones.len() < 256 {
            rt.pending_clones.push((event.dimension.to_owned(), event.pos, event.reason));
        }
        Flow::Continue
    }

    fn entity_tick_post(&self, host: &mut dyn ServerHost, event: &mut EntityTickPostEvent<'_>) {
        let kind = event.kind.to_owned();
        if !is_custom_kind(&kind) && !is_zombie_kind(&kind) {
            return;
        }
        let Some(entity) = host.entity(event.entity) else { return };
        let Some(level) = entity.level(host) else { return };
        let Some(day_time) = level.day_time(host) else { return };
        let day = day_from_time(day_time);
        let stage = stage_for_day(day);
        let seed = level.seed(host).unwrap_or(0);
        let moon = moon_for_day(seed, day);
        let moon_night = is_night(day_time) && moon.is_some();
        let Some(living) = host.living(entity) else { return };
        {
            let mut rt = RUNTIME.lock().unwrap();
            update_zombie_attrs(host, entity, living, &kind, stage, moon_night, moon, &mut rt);
        }
        if stage >= 2 && kind != "zombie_apocalypse:zombie_worms" {
            entity.set_glowing(host, true);
        }
        let _ = entity.extinguish_fire(host);
    }

    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
        if !is_custom_kind(event.kind) {
            return Flow::Continue;
        }
        if matches!(event.kind, "zombie_apocalypse:zombie_003" | "zombie_apocalypse:zombie_004") {
            return Flow::Continue;
        }
        let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host)) else {
            return Flow::Continue;
        };
        event.drops.clear();
        let mut new_drops: Vec<ItemDrop> = Vec::new();
        let mut push = |id: &str, count: i32| {
            if count <= 0 {
                return;
            }
            if let Some(mut st) = item_stack(host, id) {
                let _ = st.set_count(count as u32);
                let vx = ((rand_u32() % 200) as f64 - 100.0) / 1200.0;
                let vz = ((rand_u32() % 200) as f64 - 100.0) / 1200.0;
                new_drops.push(ItemDrop::new(st, pos, [vx, 0.2, vz], 10));
            }
        };
        match short_kind(event.kind) {
            "zombie_worms" => push("zombie_apocalypse:blood_clot", rand_range(1, 3)),
            "zombie_001" => {
                push("minecraft:bone", rand_range(1, 3));
                push("minecraft:rotten_flesh", rand_range(1, 2));
                push("zombie_apocalypse:blood_clot", rand_range(1, 3));
            }
            "zombie_002" => {
                push("minecraft:rotten_flesh", rand_range(1, 2));
                push("zombie_apocalypse:blood_clot", 1);
            }
            _ => {}
        }
        event.drops.extend(new_drops);
        Flow::Continue
    }

    fn living_incoming_damage(
        &self,
        _host: &mut dyn LevelRandomHost,
        event: &mut LivingIncomingDamageEvent<'_>,
    ) -> Flow {
        if event.cancelled || event.container.original() <= 0.0 {
            return Flow::Continue;
        }
        let attacker = if event.source.causing != 0 {
            event.source.causing
        } else {
            event.source.direct
        };
        if attacker <= 0 {
            return Flow::Continue;
        }
        let victim_eid = match u32::try_from(event.entity) {
            Ok(v) => v,
            Err(_) => return Flow::Continue,
        };
        let mut rt = RUNTIME.lock().unwrap();
        let Some(uuid) = rt.player_entities.get(&victim_eid).copied() else {
            return Flow::Continue;
        };
        if !rt.zombie_ids.contains(&(attacker as u32)) {
            return Flow::Continue;
        }
        if rt.infected.contains(&uuid) || rt.pending_infect.contains(&uuid) {
            rt.infection_hits.insert(uuid, 0);
            return Flow::Continue;
        }
        let hits = rt.infection_hits.get(&uuid).copied().unwrap_or(0) + 1;
        if hits >= 5 {
            rt.infection_hits.insert(uuid, 0);
            rt.infection_warned.remove(&uuid);
            rt.pending_infect.push(uuid);
        } else {
            rt.infection_hits.insert(uuid, hits);
        }
        Flow::Continue
    }

    fn living_entity_use_item_finish(
        &self,
        host: HostSide<'_>,
        event: &mut LivingEntityUseItemFinishEvent<'_>,
    ) {
        let HostSide::Server(host) = host else {
            return;
        };
        let id = event.stack.item().id(host);
        if id != "minecraft:golden_apple" && id != "zombie_apocalypse:antibiotics" {
            return;
        }
        let Some(entity_id) = event.entity else { return };
        let Some(entity) = host.entity(entity_id.max(0) as u32) else { return };
        let Some(uuid) = host.players().server_players().into_iter().find(|p| p.entity().id() == entity.id()).map(|p| p.uuid()) else {
            return;
        };
        let Some(living) = host.living(entity) else { return };
        if !has_effect(host, living, INFECTION_ID) {
            return;
        }
        remove_effect(host, living, INFECTION_ID);
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.infection_warned.remove(&uuid);
            rt.infection_hits.insert(uuid, 0);
        }
        if let Some(player) = host.player(uuid) {
            let _ = player.action_bar(host, Text::literal("感染已治愈"));
        }
    }

    fn potion_brew_pre(&self, host: &mut dyn ServerHost, event: &mut PotionBrewPreEvent<'_>) -> Flow {
        let Some(ingredient) = event.stacks[3].clone() else {
            return Flow::Continue;
        };
        let ing_id = item_id(host, &ingredient);
        let ing_count = ingredient.count();
        let (input_id, output_id) = if ing_id == "minecraft:nether_wart" {
            ("zombie_apocalypse:medicine_vials_water", "zombie_apocalypse:medicine_vials_pure_water")
        } else if ing_id == "minecraft:golden_apple" {
            ("zombie_apocalypse:medicine_vials_pure_water", "zombie_apocalypse:antibiotics")
        } else {
            return Flow::Continue;
        };
        let mut brewed = 0u32;
        for slot in 0..3 {
            let Some(input) = event.stacks[slot].clone() else { continue };
            if item_id(host, &input) != input_id {
                continue;
            }
            if let Some(out) = item_stack(host, output_id) {
                event.stacks[slot] = Some(out);
                brewed += 1;
            }
        }
        if brewed == 0 {
            return Flow::Continue;
        }
        let remain = ing_count.saturating_sub(brewed.min(3));
        if remain == 0 {
            event.stacks[3] = None;
        } else if let Some(mut ing) = item_stack(host, &ing_id) {
            let _ = ing.set_count(remain);
            event.stacks[3] = Some(ing);
        }
        Flow::Cancel
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { world_running: true }) {
            return;
        }
        let now = SERVER_TICK.fetch_add(1, Ordering::Relaxed) + 1;
        let players = host.players().server_players();
        if players.is_empty() {
            RUNTIME.lock().unwrap().player_entities.clear();
            RUNTIME.lock().unwrap().zombie_ids.clear();
            return;
        }
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.player_entities.clear();
            for p in &players {
                rt.player_entities.insert(p.entity().id(), p.uuid());
            }
        }
        self.tick_infection(host, &players);
        self.tick_pending_clones(host);
        if now % 5 == 0 {
            self.tick_noise(host, &players);
        }
        self.tick_zombies(host, &players, now);
        if now % 20 == 0 {
            self.tick_day_and_moon(host, &players);
        }
        if now % 100 == 0 {
            self.tick_horde(host, &players);
        }
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        SERVER_TICK.store(0, Ordering::Relaxed);
        *RUNTIME.lock().unwrap() = Runtime::new();
        *HUD.lock().unwrap() = Some(HudState::inactive());
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if !host.setting_bool("show_hud").unwrap_or(true) {
            return;
        }
        if event.gui_hidden || host.observed_screen_id().is_some() {
            return;
        }
        let Some(state) = HUD.lock().unwrap().clone() else { return };
        if !state.active {
            return;
        }
        let [width, _height] = event.batch.size();
        let line1 = format!("第 {} 天 · {}阶段「{}」", state.day, state.stage, state.stage_name);
        let w1 = event.batch.text_width(&line1);
        let x1 = ((width - w1) / 2.0).floor().max(2.0);
        event.batch.text(&line1, [x1, 4.0], 0xFFFF_FFFF, true);
        let mut y = 15.0;
        if !state.moon_name.is_empty() {
            let line2 = if state.moon_night {
                format!("{}之夜", state.moon_name)
            } else {
                format!("今晚{}升起", state.moon_name)
            };
            let w2 = event.batch.text_width(&line2);
            event.batch.text(&line2, [((width - w2) / 2.0).floor().max(2.0), y], 0xFFFF_6A6A, true);
            y += 11.0;
        }
        if state.horde_active {
            let line = "尸潮进行中";
            let w = event.batch.text_width(line);
            event.batch.text(line, [((width - w) / 2.0).floor().max(2.0), y], 0xFFFF_A040, true);
            y += 11.0;
        }
        if state.infected_secs > 0 {
            let line = format!("感染倒计时 {} 秒 · 金苹果/抗生素可治愈", state.infected_secs);
            let w = event.batch.text_width(&line);
            event.batch.text(&line, [((width - w) / 2.0).floor().max(2.0), y], 0xFFFF_4040, true);
        }
    }
}

fn update_zombie_attrs(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    kind: &str,
    stage: i32,
    moon_night: bool,
    moon: Option<Moon>,
    rt: &mut Runtime,
) {
    let moon_code = if moon_night { moon.map(Moon::code).unwrap_or(0) } else { 0 };
    let eid = entity.id();
    let old = rt.zombies.get(&eid).cloned();
    if let Some(old) = &old {
        if old.stage == stage && old.moon == moon_code {
            return;
        }
    }
    let hp_bonus = old.as_ref().map(|c| c.hp_bonus).unwrap_or(0.0);
    if kind == "zombie_apocalypse:zombie_worms" {
        let boosted = rt.zombie_worms_boost.contains(&eid);
        let hp = if boosted { 15.0 } else { 6.0 };
        living.set_attribute_base(host, "minecraft:max_health", hp);
        living.set_attribute_base(host, "minecraft:attack_damage", 3.0);
        living.set_attribute_base(host, "minecraft:movement_speed", 0.23);
        if old.is_none() {
            living.set_attribute_base(host, "minecraft:follow_range", 16.0);
        }
        let _ = living.set_health(host, hp as f32);
    } else {
        let (hp, dmg, spd) = zombie_stats(stage, moon_night, moon);
        let max_hp = hp + hp_bonus as f64;
        living.set_attribute_base(host, "minecraft:max_health", max_hp);
        living.set_attribute_base(host, "minecraft:attack_damage", dmg);
        living.set_attribute_base(host, "minecraft:movement_speed", spd);
        if old.is_none() {
            let follow = 15.0 + (rand_u32() % 1000) as f64 / 1000.0 * 5.0;
            living.set_attribute_base(host, "minecraft:follow_range", follow);
        }
        let _ = living.set_health(host, max_hp as f32);
    }
    rt.zombies.insert(eid, ZombieCache { stage, moon: moon_code, hp_bonus });
}

impl ZombieApocalypse {
    fn tick_infection(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        for p in players {
            let uuid = p.uuid();
            let Some(living) = host.living(p.entity()) else { continue };
            let Some(key) = host.effect_key(INFECTION_ID) else { continue };
            let Some(eff) = living.effect(host, key) else { continue };
            let rem = eff.duration;
            if rem == 1800 {
                let first = RUNTIME.lock().unwrap().infection_warned.insert(uuid);
                if first {
                    let _ = p.tell(host, Text::literal("感染即将发作，吃金苹果或抗生素！"));
                }
            }
            if rem < 1200 && rem > 1 && rem % 60 == 0 {
                if living.used_item_hand(host).is_none() {
                    if let Some(hp) = living.health(host) {
                        let _ = living.set_health(host, (hp - 9.0).max(0.0));
                    }
                }
            }
            if rem <= 1 {
                self.outbreak(host, *p, living);
            }
        }
    }

    fn outbreak(&self, host: &mut dyn ServerHost, player: PlayerRef, living: LivingRef) {
        let Some(level) = player.level(host) else { return };
        let Some(pos) = player.entity().position(host) else { return };
        let dim = player
            .dimension(host)
            .map(|d| d.to_string())
            .unwrap_or_else(|| "minecraft:overworld".to_owned());
        let day = level.day_time(host).map(day_from_time).unwrap_or(1);
        remove_effect(host, living, INFECTION_ID);
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.infection_warned.remove(&player.uuid());
        }
        let mut spawn_kind = |host: &mut dyn ServerHost, kind: &str, count: i32| {
            for _ in 0..count {
                let dx = rand_range(-5, 5) as f64;
                let dz = rand_range(-5, 5) as f64;
                let at = [pos[0] + dx, pos[1], pos[2] + dz];
                if let Some(id) = host.summon(&dim, kind, at, Compound::new()) {
                    if day >= 41 {
                        if kind == "zombie_apocalypse:zombie_worms" {
                            RUNTIME.lock().unwrap().zombie_worms_boost.insert(id);
                            if let Some(e) = host.entity(id) {
                                if let Some(l) = host.living(e) {
                                    l.set_attribute_base(host, "minecraft:max_health", 15.0);
                                    let _ = l.set_health(host, 15.0);
                                }
                            }
                        } else {
                            let stage = stage_for_day(day);
                            if let Some(e) = host.entity(id) {
                                if let Some(l) = host.living(e) {
                                    let (hp, dmg, spd) = zombie_stats(stage, false, None);
                                    l.set_attribute_base(host, "minecraft:max_health", hp + 20.0);
                                    l.set_attribute_base(host, "minecraft:attack_damage", dmg);
                                    l.set_attribute_base(host, "minecraft:movement_speed", spd);
                                    let _ = l.set_health(host, (hp + 20.0) as f32);
                                    RUNTIME.lock().unwrap().zombies.insert(id, ZombieCache {
                                        stage,
                                        moon: 0,
                                        hp_bonus: 20.0,
                                    });
                                }
                            }
                        }
                    }
                }
            }
        };
        spawn_kind(host, "zombie_apocalypse:zombie_001", 10);
        spawn_kind(host, "zombie_apocalypse:zombie_002", 10);
        spawn_kind(host, "zombie_apocalypse:zombie_worms", 5);
        let name = player.name(host).unwrap_or_else(|| "玩家".to_owned());
        for p in host.players().server_players() {
            let _ = p.tell(host, Text::literal(format!("感染爆发了！丧尸从 {} 体内钻出！", name)));
        }
    }

    fn tick_pending_clones(&self, host: &mut dyn ServerHost) {
        let pending: Vec<(String, [f64; 3], SpawnReason)> = {
            let mut rt = RUNTIME.lock().unwrap();
            std::mem::take(&mut rt.pending_clones)
        };
        if pending.is_empty() {
            return;
        }
        for (dim, pos, _reason) in pending {
            let Some(level) = host.level(&dim) else { continue };
            let Some(day_time) = level.day_time(host) else { continue };
            let day = day_from_time(day_time);
            let stage = stage_for_day(day);
            let loops = if stage >= 5 { 2 } else { 1 };
            for _ in 0..loops {
                if rand_u32() % 100 < 15 {
                    let _ = host.summon(&dim, "minecraft:zombie", pos, Compound::new());
                }
                if rand_u32() % 3 == 0 {
                    if let Some(id) = host.summon(&dim, "zombie_apocalypse:zombie_worms", pos, Compound::new()) {
                        if stage >= 5 {
                            RUNTIME.lock().unwrap().zombie_worms_boost.insert(id);
                            if let Some(e) = host.entity(id) {
                                if let Some(l) = host.living(e) {
                                    l.set_attribute_base(host, "minecraft:max_health", 15.0);
                                    let _ = l.set_health(host, 15.0);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    fn tick_noise(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        // 噪音：奔跑或使用物品，半径 20，皮革靴子减为 10
        for p in players {
            let Some(level) = p.level(host) else { continue };
            let Some(pp) = p.entity().position(host) else { continue };
            let Some(dim) = p.dimension(host) else { continue };
            let dim = dim.to_string();
            let using = host
                .living(p.entity())
                .and_then(|l| l.used_item_hand(host))
                .is_some();
            let sprinting = p.entity().is_sprinting(host).unwrap_or(false);
            if using || sprinting {
                let leather_boots = host
                    .living(p.entity())
                    .and_then(|l| l.equipment(host, EquipmentSlot::Feet))
                    .map(|s| s.item().id(host) == "minecraft:leather_boots")
                    .unwrap_or(false);
                let radius = if leather_boots { 10.0 } else { 20.0 };
                let min = [pp[0] - radius, pp[1] - radius, pp[2] - radius];
                let max = [pp[0] + radius, pp[1] + radius, pp[2] + radius];
                let Some(player_living) = host.living(p.entity()) else { continue };
                for e in level.entities_in(host, min, max).unwrap_or_default() {
                    let Some(kind) = entity_kind(host, e) else { continue };
                    if is_zombie_kind(&kind) {
                        if let Some(mob) = host.mob(e) {
                            let _ = mob.set_target(host, Some(player_living));
                        }
                    }
                    let _ = dim;
                }
            }
        }
        // 箭矢等投掷物吸引半径 20 内的丧尸
        let mut targets: Vec<(u32, String, [f64; 3], PlayerRef)> = Vec::new();
        for p in players {
            let Some(level) = p.level(host) else { continue };
            let Some(pp) = p.entity().position(host) else { continue };
            let min = [pp[0] - 40.0, pp[1] - 40.0, pp[2] - 40.0];
            let max = [pp[0] + 40.0, pp[1] + 40.0, pp[2] + 40.0];
            for e in level.entities_in(host, min, max).unwrap_or_default() {
                let Some(kind) = entity_kind(host, e) else { continue };
                if !matches!(kind.as_str(), "minecraft:arrow" | "minecraft:spectral_arrow" | "minecraft:trident") {
                    continue;
                }
                let first = RUNTIME.lock().unwrap().seen_projectiles.insert(e.id());
                if !first {
                    continue;
                }
                let Some(pos) = e.position(host) else { continue };
                targets.push((e.id(), kind, pos, *p));
            }
        }
        for (_id, _kind, pos, p) in targets {
            let Some(level) = p.level(host) else { continue };
            let Some(player_living) = host.living(p.entity()) else { continue };
            let min = [pos[0] - 20.0, pos[1] - 20.0, pos[2] - 20.0];
            let max = [pos[0] + 20.0, pos[1] + 20.0, pos[2] + 20.0];
            for e in level.entities_in(host, min, max).unwrap_or_default() {
                let Some(kind) = entity_kind(host, e) else { continue };
                if is_zombie_kind(&kind) {
                    if let Some(mob) = host.mob(e) {
                        let _ = mob.set_target(host, Some(player_living));
                    }
                }
            }
        }
    }

    fn tick_zombies(&self, host: &mut dyn ServerHost, players: &[PlayerRef], now: u64) {
        RUNTIME.lock().unwrap().zombie_ids.clear();
        let mut seen: HashSet<u32> = HashSet::new();
        for p in players {
            let Some(level) = p.level(host) else { continue };
            let Some(dim_id) = p.dimension(host) else { continue };
            let dim = dim_id.to_string();
            let Some(pp) = p.entity().position(host) else { continue };
            let min = [pp[0] - 28.0, pp[1] - 16.0, pp[2] - 28.0];
            let max = [pp[0] + 28.0, pp[1] + 16.0, pp[2] + 28.0];
            let Some(entities) = level.entities_in(host, min, max) else { continue };
            for e in entities {
                if !seen.insert(e.id()) {
                    continue;
                }
                let Some(kind) = entity_kind(host, e) else { continue };
                if !is_zombie_kind(&kind) {
                    continue;
                }
                RUNTIME.lock().unwrap().zombie_ids.insert(e.id());
                let Some(pos) = e.position(host) else { continue };
                let Some(living) = host.living(e) else { continue };
                let Some(day_time) = level.day_time(host) else { continue };
                let day = day_from_time(day_time);
                let stage = stage_for_day(day);
                let seed = level.seed(host).unwrap_or(0);
                let moon = moon_for_day(seed, day);
                let moon_night = is_night(day_time) && moon.is_some();
                {
                    let mut rt = RUNTIME.lock().unwrap();
                    update_zombie_attrs(host, e, living, &kind, stage, moon_night, moon, &mut rt);
                }
                if stage >= 2 {
                    e.set_glowing(host, true);
                }
                let _ = e.extinguish_fire(host);

                // 寻找 16 格内最近玩家（同维度）
                let mut nearest: Option<(f64, [f64; 3], PlayerRef)> = None;
                for other in players {
                    if !same_dimension(other, host, &dim) {
                        continue;
                    }
                    let Some(op) = other.entity().position(host) else { continue };
                    let d2 = (op[0] - pos[0]).powi(2) + (op[1] - pos[1]).powi(2) + (op[2] - pos[2]).powi(2);
                    if d2 <= 16.0 * 16.0 && nearest.as_ref().map(|n| d2 < n.0).unwrap_or(true) {
                        nearest = Some((d2, op, *other));
                    }
                }
                let Some((_d2, ppos, target_player)) = nearest else {
                    continue;
                };

                // 阶段 4+ 拆块
                if stage >= 4 && mob_griefing(host, level) {
                    self.zombie_break_block(host, level, e, pos, ppos, stage, now);
                } else {
                    RUNTIME.lock().unwrap().break_prog.remove(&e.id());
                }

                // 阶段 6+ 放圆石
                if stage >= 6 && ppos[1] - pos[1] >= 2.0 {
                    self.zombie_place_block(host, level, e, pos, ppos, now);
                }

                // 阶段 7+ 高跳
                if stage >= 7 && e.on_ground(host).unwrap_or(false) {
                    self.zombie_high_jump(host, level, e, pos, ppos, now);
                }

                // 锁定附近玩家（参考原版 AI 自动追击，这里轻量辅助）
                if let (Some(mob), Some(living_target)) = (host.mob(e), host.living(target_player.entity())) {
                    let _ = mob.set_target(host, Some(living_target));
                }
            }
        }
        // 清理不活跃实体的过期缓存
        if seen.len() < RUNTIME.lock().unwrap().zombies.len() {
            let rt = RUNTIME.lock().unwrap();
            let keep: HashSet<u32> = rt.zombies.keys().copied().collect();
            drop(rt);
            if keep.len() > 512 {
                // 保留所有；实体移除时会在下一次同 ID 复用时被 stage 比较覆盖
            }
        }
    }

    fn facing_step(entity: EntityRef, host: &dyn Host) -> (i32, i32) {
        let yaw = entity.rotation(host).map(|r| r[0]).unwrap_or(0.0).to_radians();
        let dx = -yaw.sin();
        let dz = yaw.cos();
        if dx.abs() > dz.abs() {
            (if dx >= 0.0 { 1 } else { -1 }, 0)
        } else {
            (0, if dz >= 0.0 { 1 } else { -1 })
        }
    }

    fn zombie_break_block(
        &self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        entity: EntityRef,
        pos: [f64; 3],
        _ppos: [f64; 3],
        stage: i32,
        _now: u64,
    ) {
        let (sx, sz) = Self::facing_step(entity, host);
        let base = [pos[0].floor() as i32 + sx, pos[1].floor() as i32, pos[2].floor() as i32 + sz];
        let above = [base[0], base[1] + 1, base[2]];
        if !is_true_wall(host, level, base) || !is_true_wall(host, level, above) {
            RUNTIME.lock().unwrap().break_prog.remove(&entity.id());
            return;
        }
        let cx = base[0] as f64 + 0.5;
        let cy = base[1] as f64 + 0.5;
        let cz = base[2] as f64 + 0.5;
        let d2 = (cx - pos[0]).powi(2) + (cy - pos[1]).powi(2) + (cz - pos[2]).powi(2);
        if d2 > 5.0 {
            return;
        }
        let need = if stage >= 7 { 40 } else { 100 };
        let eid = entity.id();
        let done = {
            let mut rt = RUNTIME.lock().unwrap();
            let entry = rt.break_prog.entry(eid).or_insert((base, 0));
            if entry.0 != base {
                *entry = (base, 0);
            }
            entry.1 += 1;
            entry.1 >= need
        };
        if done {
            let _ = level.remove_block(host, base, false);
            RUNTIME.lock().unwrap().break_prog.remove(&eid);
        }
    }

    fn zombie_place_block(
        &self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        entity: EntityRef,
        pos: [f64; 3],
        ppos: [f64; 3],
        now: u64,
    ) {
        if (ppos[0] - pos[0]).powi(2) + (ppos[2] - pos[2]).powi(2) > 12.0 * 12.0 {
            return;
        }
        let eid = entity.id();
        let cd = RUNTIME.lock().unwrap().place_cd.get(&eid).copied().unwrap_or(0);
        if now < cd {
            return;
        }
        let foot = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
        let below = [foot[0], foot[1] - 1, foot[2]];
        if block_collides(host, level, foot) || !block_collides(host, level, below) {
            return;
        }
        let Some(cobble) = host.block_state_id("minecraft:cobblestone") else { return };
        if level.set_block(host, foot, cobble, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).is_ok() {
            let _ = entity.teleport_to(host, [pos[0], pos[1] + 1.0, pos[2]], None);
            RUNTIME.lock().unwrap().place_cd.insert(eid, now.saturating_add(60));
        }
    }

    fn zombie_high_jump(
        &self,
        host: &mut dyn ServerHost,
        level: LevelRef,
        entity: EntityRef,
        pos: [f64; 3],
        ppos: [f64; 3],
        now: u64,
    ) {
        if (ppos[0] - pos[0]).powi(2) + (ppos[2] - pos[2]).powi(2) > 16.0 * 16.0 {
            return;
        }
        let eid = entity.id();
        let cd = RUNTIME.lock().unwrap().jump_cd.get(&eid).copied().unwrap_or(0);
        if now < cd {
            return;
        }
        let (sx, sz) = Self::facing_step(entity, host);
        let base = [pos[0].floor() as i32 + sx, pos[1].floor() as i32, pos[2].floor() as i32 + sz];
        let above = [base[0], base[1] + 1, base[2]];
        let above2 = [base[0], base[1] + 2, base[2]];
        if block_collides(host, level, base)
            && block_collides(host, level, above)
            && !block_collides(host, level, above2)
        {
            let _ = entity.set_velocity(host, [0.0, 0.65, 0.0]);
            RUNTIME.lock().unwrap().jump_cd.insert(eid, now.saturating_add(20));
        }
    }

    fn tick_day_and_moon(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        let Some(first) = players.first() else { return };
        let Some(level) = first.level(host) else { return };
        let Some(day_time) = level.day_time(host) else { return };
        let is_overworld = first
            .dimension(host)
            .map(|d| d.to_string() == "minecraft:overworld")
            .unwrap_or(false);
        let day = day_from_time(day_time);
        let tod = tick_of_day(day_time);
        let seed = level.seed(host).unwrap_or(0);
        let stage = stage_for_day(day);
        let today_moon = moon_for_day(seed, day);
        let night = is_night(day_time);

        let mut announce: Vec<String> = Vec::new();
        if is_overworld {
            // 每天开始时播报天数和舞台，并预警次日月亮
            if tod < 20 {
                let mut need_daily = false;
                let mut need_warn = false;
                {
                    let mut rt = RUNTIME.lock().unwrap();
                    if rt.last_day_announce != day {
                        rt.last_day_announce = day;
                        need_daily = true;
                    }
                    if rt.last_warn_night != day && moon_for_day(seed, day + 1).is_some() {
                        rt.last_warn_night = day;
                        need_warn = true;
                    }
                }
                if need_daily {
                    announce.push(format!("第 {} 天：丧尸进入阶段 {}「{}」——{}", day, stage, stage_name(stage), stage_desc(stage)));
                }
                if need_warn {
                    if let Some(m) = moon_for_day(seed, day + 1) {
                        announce.push(format!("明晚将升起{}：{}", m.name(), m.desc()));
                    }
                }
            }
            // 月亮升起（13000 后首次 tick 达到时播报并施加玩家效果）
            if tod >= 13000 {
                let first_apply = {
                    let mut rt = RUNTIME.lock().unwrap();
                    if rt.last_moon_apply != day {
                        rt.last_moon_apply = day;
                        true
                    } else {
                        false
                    }
                };
                if first_apply {
                    if let Some(m) = today_moon {
                        announce.push(format!("{}升起了！{}", m.name(), m.desc()));
                        for p in players {
                            if !same_dimension(p, host, "minecraft:overworld") {
                                continue;
                            }
                            if let Some(living) = host.living(p.entity()) {
                                match m {
                                    Moon::Green => add_effect(host, living, "minecraft:luck", (24000 - tod as i32).max(1), 0, true),
                                    Moon::Blue => add_effect(host, living, "minecraft:night_vision", 24000, 0, true),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        for msg in announce {
            for p in players {
                let _ = p.tell(host, Text::literal(msg.clone()));
            }
        }

        // HUD 同步
        let horde_active = RUNTIME.lock().unwrap().horde.active;
        let token = HUD_TOKEN.lock().unwrap().clone();
        if let Some(token) = token {
            for p in players {
                let infected_secs = host
                    .living(p.entity())
                    .and_then(|l| {
                        let key = host.effect_key(INFECTION_ID)?;
                        l.effect(host, key)
                    })
                    .map(|e| (e.duration.max(0) + 19) / 20)
                    .unwrap_or(0);
                let moon_name = today_moon.map(|m| m.name().to_owned()).unwrap_or_default();
                let hud = HudState {
                    active: true,
                    day: day as i32,
                    stage,
                    stage_name: stage_name(stage).to_owned(),
                    moon_name,
                    moon_night: night && today_moon.is_some(),
                    infected_secs,
                    horde_active,
                };
                let _ = token.send(host, *p, &hud);
            }
        }
    }

    fn tick_horde(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        let Some(first) = players.first() else { return };
        let Some(level) = first.level(host) else { return };
        let Some(day_time) = level.day_time(host) else { return };
        if !first.dimension(host).map(|d| d.to_string() == "minecraft:overworld").unwrap_or(false) {
            return;
        }
        let day = day_from_time(day_time);
        if day < 40 {
            return;
        }
        let mut start_now = false;
        let mut announce: Vec<String> = Vec::new();
        let mut end_now = false;
        {
            let mut rt = RUNTIME.lock().unwrap();
            if !rt.horde.active {
                if day == rt.horde.next_day - 1 && !rt.horde.warned && rt.last_day_horde_warn != day {
                    rt.horde.warned = true;
                    rt.last_day_horde_warn = day;
                    announce.push("警告：明天将爆发大规模尸潮！请做好准备。".to_owned());
                }
                if day >= rt.horde.next_day {
                    start_now = true;
                }
            } else {
                rt.horde.timer -= 100;
                rt.horde.ids.retain(|id| {
                    host.entity(*id)
                        .and_then(|e| host.living(e))
                        .is_some()
                });
                if rt.horde.ids.len() < 15 {
                    rt.horde.active = false;
                    rt.horde.warned = false;
                    rt.horde.next_day = day + 8 + rand_range(0, 4) as i64;
                    announce.push("尸潮被击退了！".to_owned());
                } else if rt.horde.timer <= 0 {
                    rt.horde.active = false;
                    rt.horde.warned = false;
                    rt.horde.ids.clear();
                    rt.horde.next_day = day + 8 + rand_range(0, 4) as i64;
                    announce.push("尸潮结束了，你撑到了最后！".to_owned());
                } else {
                    if rt.horde.next_announce <= 0 {
                        announce.push(format!("尸潮来袭中：剩余约 {} 只丧尸。", rt.horde.ids.len()));
                        rt.horde.next_announce = 200;
                    } else {
                        rt.horde.next_announce -= 100;
                    }
                }
            }
        }
        if start_now {
            let target = 150 + rand_range(0, 150);
            let mut ids: Vec<u32> = Vec::new();
            for p in players {
                if !same_dimension(p, host, "minecraft:overworld") {
                    continue;
                }
                let Some(pp) = p.entity().position(host) else { continue };
                let Some(pl) = p.level(host) else { continue };
                let existing = pl
                    .entities_in(
                        host,
                        [pp[0] - 150.0, pp[1] - 64.0, pp[2] - 150.0],
                        [pp[0] + 150.0, pp[1] + 64.0, pp[2] + 150.0],
                    )
                    .unwrap_or_default();
                let mut total_existing = 0i32;
                let player_living = host.living(p.entity());
                for e in existing {
                    let Some(kind) = entity_kind(host, e) else { continue };
                    if is_zombie_kind(&kind) || kind == "zombie_apocalypse:zombie_worms" {
                        total_existing += 1;
                        ids.push(e.id());
                        if let (Some(mob), Some(pl)) = (host.mob(e), player_living) {
                            let _ = mob.set_target(host, Some(pl));
                        }
                    }
                }
                let need = (target - total_existing).clamp(0, 300);
                let dim = "minecraft:overworld".to_owned();
                for _ in 0..need {
                    let angle = (rand_u32() % 3600) as f64 / 3600.0 * std::f64::consts::TAU;
                    let dist = 100.0 + (rand_u32() % 5000) as f64 / 100.0;
                    let at = [pp[0] + angle.cos() * dist, pp[1], pp[2] + angle.sin() * dist];
                    let roll = rand_u32() % 100;
                    let kind = if roll < 7 {
                        "zombie_apocalypse:zombie_004"
                    } else if roll < 17 {
                        "zombie_apocalypse:zombie_003"
                    } else if roll < 27 {
                        "zombie_apocalypse:zombie_worms"
                    } else if roll < 42 {
                        "zombie_apocalypse:zombie_002"
                    } else if roll < 62 {
                        "zombie_apocalypse:zombie_001"
                    } else {
                        "minecraft:zombie"
                    };
                    if let Some(id) = host.summon(&dim, kind, at, Compound::new()) {
                        ids.push(id);
                        if let Some(e) = host.entity(id) {
                            if let (Some(mob), Some(pl)) = (host.mob(e), player_living) {
                                let _ = mob.set_target(host, Some(pl));
                            }
                        }
                    }
                }
            }
            {
                let mut rt = RUNTIME.lock().unwrap();
                rt.horde.active = true;
                rt.horde.timer = 6000;
                rt.horde.target = target;
                rt.horde.ids = ids;
                rt.horde.next_announce = 200;
                rt.horde.next_refill = 100;
                rt.horde.warned = true;
            }
            announce.push(format!("尸潮爆发了！约 {} 只丧尸正从四面八方涌来，坚持 5 分钟！", target));
        }

        // 存活不足 50 时补刷
        let refill = {
            let mut rt = RUNTIME.lock().unwrap();
            if !rt.horde.active {
                false
            } else {
                rt.horde.next_refill -= 100;
                if rt.horde.next_refill <= 0 {
                    rt.horde.next_refill = 100;
                    rt.horde.ids.len() < 50
                } else {
                    false
                }
            }
        };
        if refill {
            let mut added: Vec<u32> = Vec::new();
            for p in players {
                if !same_dimension(p, host, "minecraft:overworld") {
                    continue;
                }
                if rand_u32() % 100 >= 40 {
                    continue;
                }
                let Some(pp) = p.entity().position(host) else { continue };
                let count = 20 + rand_range(0, 30);
                for _ in 0..count {
                    let angle = (rand_u32() % 3600) as f64 / 3600.0 * std::f64::consts::TAU;
                    let dist = 100.0 + (rand_u32() % 5000) as f64 / 100.0;
                    let at = [pp[0] + angle.cos() * dist, pp[1], pp[2] + angle.sin() * dist];
                    let roll = rand_u32() % 100;
                    let kind = if roll < 7 {
                        "zombie_apocalypse:zombie_004"
                    } else if roll < 17 {
                        "zombie_apocalypse:zombie_003"
                    } else if roll < 27 {
                        "zombie_apocalypse:zombie_worms"
                    } else if roll < 42 {
                        "zombie_apocalypse:zombie_002"
                    } else if roll < 62 {
                        "zombie_apocalypse:zombie_001"
                    } else {
                        "minecraft:zombie"
                    };
                    if let Some(id) = host.summon("minecraft:overworld", kind, at, Compound::new()) {
                        added.push(id);
                        if let (Some(e), Some(pl)) = (host.entity(id), host.living(p.entity())) {
                            if let Some(mob) = host.mob(e) {
                                let _ = mob.set_target(host, Some(pl));
                            }
                        }
                    }
                }
            }
            if !added.is_empty() {
                RUNTIME.lock().unwrap().horde.ids.extend(added);
            }
        }
        for msg in announce {
            for p in players {
                let _ = p.tell(host, Text::literal(msg.clone()));
            }
        }
    }
}

fn _keep_unused(_: Option<&[u8]>) {}
