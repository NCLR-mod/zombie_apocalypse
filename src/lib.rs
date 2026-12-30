//! 惊变一百天 —— 按 Zombie Apocalypses 1.3.11 规则还原：阶段进化、血月、尸潮、感染、医疗物品与自定义丧尸。

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use horizon_core::nbt::Compound;
use mod_api::{ModelPart, HostTransaction};
#[allow(unused_variables, unused_imports)]
mod render_models;
mod horde;
mod awareness;
mod environment;
use horde::Horde;
#[cfg(test)]
mod tests;
use mod_api::{
    ActiveEffect, BlockEntityDrawContext, BuildCreativeModeTabContentsEvent, EntitySizeEvent, BlockEntityPart, BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent, BlockPart,
    BlockShapeKind, BlockUpdateFlags, ClientHost, ClipBlock, ClipFluid, Command, CommandArgumentValue,
    CommandSource, ComponentId, EntityRef, EntityRenderer, EntityRenderState, EntityTickPostEvent,
    EquipmentSlot, FinalizeSpawnEvent, Flow, GameRuleValue, GuiRenderPostEvent, Hand, Host, HostBlockStates,
    HostSide, Hooks, IPayloadContext, Identifier, InteractionResult, ItemDrop, ItemPart, ItemResource, ItemStack,
    LevelRandomHost, LevelRef, LivingDropsEvent, LivingEntityUseItemFinishEvent,
    LivingExperienceDropEvent, LivingIncomingDamageEvent, LivingRef, MenuContainer, MenuPart, MenuSlotRulesEvent,
    MobSpawnPlacementCheckEvent, ModContainer, PayloadCodec, PayloadId, PlayerRef, PotionBrewPreEvent,
    RegisterCommandsEvent, RegisterEntityRenderersEvent, Registrar, RegistrationContext,
    RightClickBlockEvent, RunModCommandEvent, Screen, ScreenDrawEvent, ScreenEvent, ScreenSlot, ServerHost,
    ServerStoppedEvent, ServerTickEvent, ServerTickPhase, SettingSpec, SpawnCheck, SpawnReason, Tag, Text,
    ToClient, UseItemEvent, UseOnEvent,
};

const HUD_CHANNEL: &str = "zombie_apocalypse:hud";
const SWING_CHANNEL: &str = "zombie_apocalypse:swing";
const INFECTION_ID: &str = "zombie_apocalypse:infection";

static RNG: AtomicU64 = AtomicU64::new(0x2E5A_43D2_9B17_1C0B);
static SERVER_TICK: AtomicU64 = AtomicU64::new(0);
static HUD_TOKEN: Mutex<Option<ToClient<HudState>>> = Mutex::new(None);
static HUD: Mutex<Option<HudState>> = Mutex::new(None);
static SWING_TOKEN: Mutex<Option<ToClient<SwingState>>> = Mutex::new(None);
static CLIENT_SWINGS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static CLIENT_ATTACKS: LazyLock<Mutex<HashMap<u32, f32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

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

#[derive(Clone, Debug, PayloadCodec)]
struct SwingState {
    entity_id: i32,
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

#[derive(Clone)]
struct ZombieCache {
    stage: i32,
    moon: i32,
    hp_bonus: f32,
}

struct Outbreak {
    player: u128,
    level: String,
    origin: [f64; 3],
    remaining: u8,
    attempts: u8,
}

struct Runtime {
    last_day_announce: i64,
    last_warn_night: i64,
    last_moon_apply: i64,
    moon_cache: Option<(i64, i64, Option<Moon>)>,
    horde: Horde,
    zombies: HashMap<u32, ZombieCache>,
    break_prog: HashMap<u32, ([i32; 3], mod_api::BlockState, i32)>,
    place_cd: HashMap<u32, u64>,
    jump_cd: HashMap<u32, u64>,
    infection_hits: HashMap<u128, u32>,
    infection_warned: HashSet<u128>,
    zombie_worms_boost: HashSet<u32>,
    pending_clones: Vec<(String, [f64; 3], SpawnReason)>,
    seen_projectiles: HashSet<u32>,
    stimuli: HashMap<u128, awareness::Stimulus>,
    player_entities: HashMap<u32, u128>,
    zombie_ids: HashSet<u32>,
    pending_infect: HashSet<u128>,
    infected: HashSet<u128>,
    creeper_adjusted: HashSet<u32>,
    worms: HashMap<u32, WormState>,
    langs: HashMap<u128, String>,
    pending_swings: Vec<u32>,
    outbreaks: std::collections::VecDeque<Outbreak>,
}

#[derive(Clone, Copy, Default)]
struct WormState {
    emerged: bool,
    timer: i32,
    pounce_cd: u64,
}

impl Runtime {
    fn record_hit(&mut self, uuid: u128) {
        if self.infected.contains(&uuid) || self.pending_infect.contains(&uuid) {
            self.infection_hits.insert(uuid, 0);
            return;
        }
        let hits = self.infection_hits.get(&uuid).copied().unwrap_or(0) + 1;
        if hits >= 5 {
            self.infection_hits.insert(uuid, 0);
            self.infection_warned.remove(&uuid);
            self.pending_infect.insert(uuid);
        } else {
            self.infection_hits.insert(uuid, hits);
        }
    }

    fn clear_infection(&mut self, uuid: u128) {
        self.infected.remove(&uuid);
        self.pending_infect.remove(&uuid);
        self.infection_warned.remove(&uuid);
        self.infection_hits.remove(&uuid);
    }

    fn new() -> Self {
        Self {
            last_day_announce: 0,
            last_warn_night: 0,
            last_moon_apply: 0,
            moon_cache: None,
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
            stimuli: HashMap::new(),
            player_entities: HashMap::new(),
            zombie_ids: HashSet::new(),
            pending_infect: HashSet::new(),
            infected: HashSet::new(),
            creeper_adjusted: HashSet::new(),
            worms: HashMap::new(),
            langs: HashMap::new(),
            pending_swings: Vec::new(),
            outbreaks: Default::default(),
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

fn rand_f64() -> f64 {
    rand_u32() as f64 / (u32::MAX as f64 + 1.0)
}

fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("minecraft:").or_else(|| kind.strip_prefix("zombie_apocalypse:")).unwrap_or(kind)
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

// Only modify our own spawns and the ordinary overworld zombie. Other dimensions,
// spawners, commands and other mods retain their own placement rules.
fn first_spawn_day(kind: &str) -> Option<i64> {
    match kind {
        "minecraft:zombie" | "minecraft:husk" | "minecraft:zombie_villager"
        | "minecraft:drowned" | "zombie_apocalypse:zombie_001"
        | "zombie_apocalypse:zombie_002" | "zombie_apocalypse:zombie_worms" => Some(2),
        "zombie_apocalypse:zombie_003" => Some(21),
        "zombie_apocalypse:zombie_004" => Some(41),
        _ => None,
    }
}

fn survival_target(host: &dyn ServerHost, p: PlayerRef) -> bool {
    !p.is_creative(host).unwrap_or(true) && !p.is_spectator(host).unwrap_or(true)
        && p.entity().is_alive(host).unwrap_or(false)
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
        5 => "丧尸最大生命提升 10",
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


fn player_lang(uuid: u128) -> String {
    RUNTIME
        .lock()
        .unwrap()
        .langs
        .get(&uuid)
        .cloned()
        .unwrap_or_else(|| "zh".to_owned())
}

fn stage_desc_en(stage: i32) -> &'static str {
    match stage {
        1 => "Zombies are still normal",
        2 => "Zombies begin to mutate (glowing)",
        3 => "Zombies start running faster",
        4 => "Zombies can break blocks (slow)",
        5 => "Zombies have more health",
        6 => "Zombies can place blocks",
        7 => "Zombies break blocks faster and jump high",
        8 => "Zombies run even faster",
        9 => "Zombies hit harder +2 damage",
        _ => "Zombie spawns doubled!",
    }
}

fn moon_name_lang(m: Moon, lang: &str) -> &'static str {
    match lang {
        "zh" => m.name(),
        "th" => match m {
            Moon::Blood => "พระจันทร์สีเลือด",
            Moon::Yellow => "พระจันทร์สีเหลือง",
            Moon::Green => "พระจันทร์สีเขียว",
            Moon::Blue => "พระจันทร์สีฟ้า",
        },
        _ => match m {
            Moon::Blood => "Blood Moon",
            Moon::Yellow => "Yellow Moon",
            Moon::Green => "Green Moon",
            Moon::Blue => "Blue Moon",
        },
    }
}

fn moon_desc_lang(m: Moon, lang: &str) -> &'static str {
    match lang {
        "zh" => m.desc(),
        "th" => match m {
            Moon::Blood => "มอนสเตอร์จะโหดขึ้นมาก!",
            Moon::Yellow => "มอนสเตอร์จะอ่อนแอลง",
            Moon::Green => "ผู้เล่นจะโชคดีขึ้น",
            Moon::Blue => "ผู้เล่นจะมองเห็นในที่มืดได้",
        },
        _ => match m {
            Moon::Blood => "Monsters will be tougher!",
            Moon::Yellow => "Monsters will be weaker",
            Moon::Green => "Players get lucky",
            Moon::Blue => "Players get night vision",
        },
    }
}

#[derive(Clone, Copy)]
enum Notice {
    Daily(i64, i32),
    MoonWarn(Moon),
    MoonRise(Moon),
    HordeWarn,
    HordeStart,
    HordeRetreat,
    HordeStatus(usize),
}

fn moon_warn_text(m: Moon, lang: &str) -> String {
    match (m, lang) {
        (Moon::Blood, "zh") => format!("明晚将升起{}：{}", m.name(), m.desc()),
        (Moon::Yellow, "zh") | (Moon::Green, "zh") | (Moon::Blue, "zh") => format!("明晚将升起{}：{}", m.name(), m.desc()),
        (Moon::Blood, "th") => "§c⚠ คืนพรุ่งนี้... พระจันทร์สีเลือด §cจะมาเยือน มอนสเตอร์จะโหดขึ้นมาก!".to_owned(),
        (Moon::Yellow, "th") => "§e⚠ คืนพรุ่งนี้... พระจันทร์สีเหลือง §eจะมาเยือน มอนสเตอร์จะอ่อนแอลง".to_owned(),
        (Moon::Green, "th") => "§a⚠ คืนพรุ่งนี้... พระจันทร์สีเขียว §aจะมาเยือน ผู้เล่นจะโชคดีขึ้น".to_owned(),
        (Moon::Blue, "th") => "§b⚠ คืนพรุ่งนี้... พระจันทร์สีฟ้า §bจะมาเยือน ผู้เล่นจะมองเห็นในที่มืดได้".to_owned(),
        _ => {
            let color = match m { Moon::Blood => "§c", Moon::Yellow => "§e", Moon::Green => "§a", Moon::Blue => "§b" };
            format!("{}⚠ Tomorrow night... {} {}approaches! {}", color, moon_name_lang(m, lang), color, moon_desc_lang(m, lang))
        }
    }
}

fn moon_rise_text(m: Moon, lang: &str) -> String {
    match lang {
        "zh" => format!("{}升起了！{}", m.name(), m.desc()),
        "th" => match m {
            Moon::Blood => "§c☽ พระจันทร์สีเลือด §cปรากฏขึ้นแล้ว... ระวังตัวให้ดี!".to_owned(),
            Moon::Yellow => "§e☽ พระจันทร์สีเหลือง §eปรากฏขึ้นแล้ว มอนสเตอร์อ่อนแอลง".to_owned(),
            Moon::Green => "§a☽ พระจันทร์สีเขียว §aปรากฏขึ้นแล้ว โชคดีมีชัย!".to_owned(),
            Moon::Blue => "§b☽ พระจันทร์สีฟ้า §bปรากฏขึ้นแล้ว มองเห็นในที่มืดได้".to_owned(),
        },
        _ => {
            let color = match m { Moon::Blood => "§c", Moon::Yellow => "§e", Moon::Green => "§a", Moon::Blue => "§b" };
            format!("{}☽ {} {}has risen! {}", color, moon_name_lang(m, lang), color, moon_desc_lang(m, lang))
        }
    }
}

fn notice_text(n: Notice, lang: &str) -> String {
    match n {
        Notice::Daily(day, stage) => match lang {
            "zh" => format!("第 {} 天：丧尸进入阶段 {}「{}」——{}", day, stage, stage_name(stage), stage_desc(stage)),
            "th" => format!("§6☀ วันที่ {} §7- §f{}", day, stage_desc_en(stage)),
            _ => format!("§6☀ Day {} §7- §f{}", day, stage_desc_en(stage)),
        },
        Notice::MoonWarn(m) => moon_warn_text(m, lang),
        Notice::MoonRise(m) => moon_rise_text(m, lang),
        Notice::HordeWarn => match lang {
            "zh" => "警告：明天将爆发大规模尸潮！请做好准备。".to_owned(),
            "th" => "§c⚠ §lฝูงซอมบี้กำลังจะบุก! เตรียมตัวให้พร้อม! §c⚠".to_owned(),
            _ => "§c⚠ §lA zombie horde is approaching! Get ready! §c⚠".to_owned(),
        },
        Notice::HordeStart => match lang {
            "zh" => "尸潮爆发了！丧尸将分批涌来，坚持 5 分钟！".to_owned(),
            "th" => "§4§l⚠⚠⚠ ฝูงซอมบี้บุกแล้ว! ⚠⚠⚠".to_owned(),
            _ => "§4§l⚠⚠⚠ THE HORDE HAS ARRIVED! ⚠⚠⚠".to_owned(),
        },
        Notice::HordeRetreat => match lang {
            "zh" => "尸潮被击退了！".to_owned(),
            "th" => "§aฝูงซอมบี้ถูกกำจัดแล้ว!".to_owned(),
            _ => "§aThe horde has been defeated!".to_owned(),
        },
        Notice::HordeStatus(rem) => match lang {
            "zh" => format!("尸潮来袭中：剩余约 {} 只丧尸。", rem),
            "th" => format!("§cซอมบี้เหลือ {} ตัว", rem),
            _ => format!("§c{} zombies remaining", rem),
        },
    }
}

fn infection_warning_text(lang: &str) -> &'static str {
    match lang {
        "zh" => "§c§l感染即将发作！吃金苹果或抗生素！",
        "th" => "§c§lอาการติดเชื้อกำลังจะเริ่มทำลาย! รีบกิน Golden Apple หรือยาปฏิชีวนะ!",
        _ => "§c§lThe infection is about to ravage your body! Eat a Golden Apple or Antibiotics!",
    }
}

fn infection_spawned_text(lang: &str, name: &str) -> String {
    match lang {
        "zh" => format!("感染爆发了！丧尸从 {} 体内钻出！", name),
        "th" => "§c§lการติดเชื้อระเบิด! ซอมบี้ถือกำเนิดจากร่างกายของคุณ!".to_owned(),
        _ => format!("§c§lThe infection erupted! Zombies burst from {}'s body!", name),
    }
}

fn cured_text(lang: &str) -> &'static str {
    match lang {
        "zh" => "感染已治愈",
        "th" => "§a§lติดเชื้อถูกรักษาแล้ว!",
        _ => "§a§lInfection cured!",
    }
}

fn language_name(lang: &str) -> &'static str {
    match lang {
        "zh" => "中文",
        "th" => "ไทย",
        _ => "English",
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

fn moon_for_day(seed: i64, day: i64) -> Option<Moon> {
    if let Some((s, d, moon)) = RUNTIME.lock().unwrap().moon_cache {
        if (s, d) == (seed, day) { return moon; }
    }
    let moon = calculate_moon(seed, day);
    RUNTIME.lock().unwrap().moon_cache = Some((seed, day, moon));
    moon
}

fn calculate_moon(world_seed: i64, day: i64) -> Option<Moon> {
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

fn looting_level(host: &dyn ServerHost, causing: i32) -> i32 {
    if causing == 0 {
        return 0;
    }
    let Some(entity) = host.entity(causing as u32) else { return 0 };
    let Some(living) = host.living(entity) else { return 0 };
    let Some(stack) = living.hand_item(host, Hand::Main) else { return 0 };
    let resource = ItemResource::of(&stack);
    let Some(component) = ComponentId::new("minecraft:enchantments") else { return 0 };
    let Some(Tag::Compound(root)) = resource.value(host, &component) else { return 0 };
    let levels = match root.get(&"levels".into()) {
        Some(Tag::Compound(inner)) => inner,
        _ => &root,
    };
    match levels.get(&"minecraft:looting".into()) {
        Some(Tag::Int(n)) => (*n).max(0),
        Some(Tag::Byte(n)) => i32::from(*n).max(0),
        Some(Tag::Short(n)) => i32::from(*n).max(0),
        _ => 0,
    }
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

fn same_dimension(p: &PlayerRef, host: &dyn Host, dimension: &str) -> bool {
    p.dimension(host)
        .map(|d| d.to_string() == dimension)
        .unwrap_or(false)
}

fn mob_griefing(host: &dyn ServerHost, level: LevelRef) -> bool {
    matches!(
        level.game_rule(host, "minecraft:mob_griefing"),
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
    if collision_height(host, level, state, pos) < 0.9 || host.block_entity(level, pos).is_some() {
        return false;
    }
    let hardness = host.block_states().destroy_speed(state).unwrap_or(-1.0);
    (0.0..=5.0).contains(&hardness)
}

fn zombie_stats(kind: &str, stage: i32, moon_night: bool, moon: Option<Moon>) -> (f64, f64, f64) {
    // Base values correspond to horizon/entity_type. Stage bonuses precede moon multipliers.
    let (mut hp, mut dmg, mut spd) = match kind {
        "zombie_apocalypse:zombie_001" => (30.0, 4.0, 0.10),
        "zombie_apocalypse:zombie_002" => (50.0, 2.0, 0.30),
        "zombie_apocalypse:zombie_003" => (80.0, 4.5, 0.50),
        "zombie_apocalypse:zombie_004" => (80.0, 6.0, 0.50),
        _ => (20.0, 3.0, 0.23),
    };
    if stage >= 3 { spd += 0.05; }
    if stage >= 5 { hp += 10.0; }
    if stage >= 8 { spd += 0.07; }
    if stage >= 9 { dmg += 2.0; }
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

impl VialPart {
    fn fill(&self, host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) -> bool {
        let Ok(()) = host.transaction(|host, _| {
            let slot = match hand {
                Hand::Main => u32::try_from(player.selected_slot(host).ok_or(())?).map_err(|_| ())?,
                Hand::Off => 40,
            };
            let held = host.living(player.entity()).and_then(|l| l.hand_item(host, hand)).ok_or(())?;
            if item_id(host, &held) != "zombie_apocalypse:medicine_vials" { return Err(()); }
            let filled = item_stack(host,"zombie_apocalypse:medicine_vials_water").ok_or(())?;
            if player.is_creative(host).ok_or(())? {
                return player.give_stack(host, filled).map_err(|_| ());
            }
            if let Some(rest) = held.shrink(1) {
                player.set_inventory_slot(host, slot, Some(rest)).map_err(|_| ())?;
                player.give_stack(host, filled).map_err(|_| ())
            } else {
                player.set_inventory_slot(host, slot, Some(filled)).map_err(|_| ())
            }
        }) else { return false };
        let _ = player.entity().play_sound(host, "minecraft:item.bottle.fill", 1.0, 1.0);
        true
    }

    fn is_water(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> bool {
        let Some(water) = host.fluid_key("minecraft:water") else { return false };
        level
            .fluid_state(host, pos)
            .map(|f| f.fluid == water && f.amount > 0)
            .unwrap_or(false)
    }
}

#[mod_api::horizon_part]
impl ItemPart for VialPart {
    fn use_on(&self, side: HostSide<'_>, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else {
            return None;
        };
        if event.hand != Hand::Main && event.hand != Hand::Off {
            return None;
        }
        let level = host.player(event.player)?.level(host)?;
        let id = block_id(host, level, event.pos)?;
        if id == "minecraft:water_cauldron" {
            let level_prop = level.block_property(host, event.pos, "level").unwrap_or_default();
            let lv: i32 = level_prop.parse().unwrap_or(0);
            if lv <= 0 {
                return None;
            }
            let player = host.player(event.player)?;
            if !self.fill(host, player, event.hand) {
                return None;
            }
            if lv <= 1 {
                if let Some(empty) = host.block_state_id("minecraft:cauldron") {
                    let _ = level.set_block(host, event.pos, empty, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
                }
            } else {
                let _ = host.set_block_property(event.pos, "level", &(lv - 1).to_string());
            }
            return Some(InteractionResult::SuccessServer);
        }
        if Self::is_water(host, level, event.pos) {
            let player = host.player(event.player)?;
            if self.fill(host, player, event.hand) {
                return Some(InteractionResult::SuccessServer);
            }
        }
        None
    }

    fn use_item(&self, side: HostSide<'_>, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = side else {
            return None;
        };
        if event.hand != Hand::Main && event.hand != Hand::Off {
            return None;
        }
        let player = host.player(event.player)?;
        let level = player.level(host)?;
        let eye = player.entity().eye_position(host)?;
        let rot = player.entity().rotation(host)?;
        let yaw = (rot[0] as f64).to_radians();
        let pitch = (rot[1] as f64).to_radians();
        let dir = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
        let end = [eye[0] + dir[0] * 5.0, eye[1] + dir[1] * 5.0, eye[2] + dir[2] * 5.0];
        let solid = level
            .clip(host, eye, end, ClipBlock::Collider, ClipFluid::None)
            .filter(|hit| !hit.miss)
            .map(|hit| {
                (hit.location[0] - eye[0]).powi(2)
                    + (hit.location[1] - eye[1]).powi(2)
                    + (hit.location[2] - eye[2]).powi(2)
            });
        let mut hit_water = false;
        for step in 1..=50 {
            let t = step as f64 * 0.1;
            let x = eye[0] + dir[0] * t;
            let y = eye[1] + dir[1] * t;
            let z = eye[2] + dir[2] * t;
            let pos = [x.floor() as i32, y.floor() as i32, z.floor() as i32];
            if let Some(d2) = solid {
                if t * t > d2 + 0.01 {
                    break;
                }
            }
            if Self::is_water(host, level, pos) {
                hit_water = true;
                break;
            }
        }
        if hit_water && self.fill(host, player, event.hand) {
            Some(InteractionResult::SuccessServer)
        } else {
            None
        }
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

struct MobAssets {
    root: ModelPart,
    anims: Vec<(String, mod_api::KeyframeAnimation)>,
}

impl MobAssets {
    fn new(mesh: mod_api::MeshDefinition, defs: &'static [render_models::AnimDef]) -> Self {
        let root = mod_api::LayerDefinition::create(mesh, 64, 64).bake_root();
        let anims = defs
            .iter()
            .map(|d| {
                let mut bones: Vec<(String, Vec<mod_api::AnimationChannel>)> = Vec::new();
                for ch in d.channels {
                    let target = match ch.target {
                        render_models::AnimTarget::POS => mod_api::AnimationTarget::Position,
                        render_models::AnimTarget::ROT => mod_api::AnimationTarget::Rotation,
                        render_models::AnimTarget::SCALE => mod_api::AnimationTarget::Scale,
                    };
                    let keyframes = ch
                        .keys
                        .iter()
                        .map(|k| mod_api::Keyframe {
                            time: k[0],
                            pre: [k[1], k[2], k[3]],
                            post: [k[1], k[2], k[3]],
                            interpolation: mod_api::Interpolation::Linear,
                        })
                        .collect::<Vec<_>>();
                    let channel = mod_api::AnimationChannel { target, keyframes };
                    if let Some((_, list)) = bones.iter_mut().find(|(b, _)| b == ch.bone) {
                        list.push(channel);
                    } else {
                        bones.push((ch.bone.to_string(), vec![channel]));
                    }
                }
                let holder = mod_api::AnimationHolder {
                    id: Identifier::parse(&format!("zombie_apocalypse:{}", d.name.to_lowercase())).expect("anim id"),
                    length: d.length,
                    looping: d.looping,
                    bones,
                    types: Vec::new(),
                };
                let baked = holder.bake(&root).expect("bake animation");
                (d.name.to_string(), baked)
            })
            .collect();
        Self { root, anims }
    }

    fn anim(&self, name: &str) -> Option<&mod_api::KeyframeAnimation> {
        self.anims.iter().find(|(n, _)| n == name).map(|(_, a)| a)
    }
}

static ASSETS_001: LazyLock<MobAssets> =
    LazyLock::new(|| MobAssets::new(render_models::model_zombie001(), render_models::ANIMS_ZOMBIE001));
static ASSETS_002: LazyLock<MobAssets> =
    LazyLock::new(|| MobAssets::new(render_models::model_zombie002(), render_models::ANIMS_ZOMBIE002));
static ASSETS_003: LazyLock<MobAssets> =
    LazyLock::new(|| MobAssets::new(render_models::model_zombie003(), render_models::ANIMS_ZOMBIE003));
static ASSETS_004: LazyLock<MobAssets> =
    LazyLock::new(|| MobAssets::new(render_models::model_zombie004(), render_models::ANIMS_ZOMBIE004));
static ASSETS_WORMS: LazyLock<MobAssets> =
    LazyLock::new(|| MobAssets::new(render_models::model_worms(), render_models::ANIMS_WORMS));

/// 客户端记录每只蠕虫的上次可见 age 与钻出动画起点 age：隐藏期间引擎不调用渲染，重新出现即视为钻出。
static WORM_CLIENT: LazyLock<Mutex<HashMap<u32, (f32, f32)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn worm_emerge_start(id: u32, age: f32) -> f32 {
    let Ok(mut map) = WORM_CLIENT.lock() else { return age; };
    if map.len() > 256 {
        map.retain(|_, (last, _)| (age - *last).abs() < 2.0);
    }
    if let Some((last, start)) = map.get_mut(&id) {
        if *last <= age && age - *last <= 1.5 {
            *last = age;
            return *start;
        }
        *last = age;
        *start = age;
        return age;
    }
    map.insert(id, (age, age));
    age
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

    fn assets(&self) -> &'static MobAssets {
        match self.0 {
            CustomMob::Worms => &ASSETS_WORMS,
            CustomMob::Zombie001 => &ASSETS_001,
            CustomMob::Zombie002 => &ASSETS_002,
            CustomMob::Zombie003 => &ASSETS_003,
            CustomMob::Zombie004 => &ASSETS_004,
        }
    }
}

impl CustomMobRenderer {
    /// 服务端在丧尸近战命中时下发 swing 负载；这里把它换成该实体的攻击动画起点 age。
    fn attack_elapsed(&self, entity_id: u32, age: f32) -> Option<f32> {
        let mut starts = CLIENT_ATTACKS.lock().unwrap();
        if starts.len() > 256 {
            starts.retain(|_, s| *s <= age + 1.0 && age - *s < 20.0);
        }
        let mut start = starts.get(&entity_id).copied();
        let mut swings = CLIENT_SWINGS.lock().unwrap();
        if swings.len() > 512 {
            swings.clear();
        }
        if swings.remove(&entity_id) {
            starts.insert(entity_id, age);
            start = Some(age);
        }
        match start {
            Some(s) if age >= s && age - s < self.attack_seconds() * 20.0 => Some(age - s),
            Some(_) => {
                starts.remove(&entity_id);
                None
            }
            None => None,
        }
    }

    /// 参考本模组各 ATTACK 关键帧动画的时长（秒），对应 render_models 中的 AnimDef.length。
    fn attack_seconds(&self) -> f32 {
        match self.0 {
            CustomMob::Zombie001 => 0.4583,
            CustomMob::Zombie002 => 0.7083,
            CustomMob::Zombie003 => 0.3378,
            CustomMob::Zombie004 => 0.3378,
            CustomMob::Worms => 0.5,
        }
    }
}

impl EntityRenderer for CustomMobRenderer {
    fn submit(
        &self,
        entity: &EntityRenderState,
        draw: &mut dyn BlockEntityDrawContext,
    ) -> Result<(), String> {
        draw.rotate_about([0.0, 1.0, 0.0], -entity.yaw, [0.0, 0.0, 0.0]);
        let living = entity.living.as_ref();
        if let Some(l) = living {
            if l.death_time > 0.0 {
                // 原版 LivingEntityRenderer.setupRotations 的倒地：绕 Z 轴在 20 tick 内翻倒
                let t = (l.death_time / 20.0).clamp(0.0, 1.0);
                draw.rotate_about([0.0, 0.0, 1.0], 90.0 * t, [0.0, 0.15, 0.0]);
            }
        }
        let assets = self.assets();
        let mut root = assets.root.clone();
        let age = entity.age;
        let dead = living.map(|l| l.death_time > 0.0).unwrap_or(false);
        let attack = if dead { None } else { self.attack_elapsed(entity.id, age) };
        let apply_attack = |root: &mut ModelPart, attack: Option<f32>| {
            if let (Some(elapsed), Some(anim)) = (attack, assets.anim("ATTACK")) {
                let mut state = mod_api::AnimationState::new();
                state.start((age - elapsed).round() as i32);
                anim.apply(root, &state, age);
            }
        };
        if matches!(self.0, CustomMob::Worms) {
            // 参考蠕虫顺序：CRAWL_UP → WALK → ATTACK → STILL；隐藏时不渲染。
            let start = worm_emerge_start(entity.id, age);
            if let Some(crawl) = assets.anim("CRAWL_UP") {
                let mut state = mod_api::AnimationState::new();
                state.start(start.round() as i32);
                crawl.apply(&mut root, &state, age);
            }
            if let Some(l) = living {
                if l.walk_animation_speed > 0.001 && l.death_time <= 0.0 {
                    if let Some(walk) = assets.anim("WALK") {
                        walk.apply_walk(&mut root, l.walk_animation_pos, l.walk_animation_speed, 2.0, 2.5);
                    }
                }
            }
            apply_attack(&mut root, attack);
            if let Some(still) = assets.anim("STILL") {
                let mut state = mod_api::AnimationState::new();
                state.start(0);
                still.apply(&mut root, &state, age);
            }
        } else {
            // 参考人形顺序（重置姿势后）：WALK → STILL → ATTACK → DEATH。
            if let Some(l) = living {
                if l.walk_animation_speed > 0.001 && l.death_time <= 0.0 {
                    if let Some(walk) = assets.anim("WALK") {
                        walk.apply_walk(&mut root, l.walk_animation_pos, l.walk_animation_speed, 2.0, 2.5);
                    }
                }
            }
            if let Some(still) = assets.anim("STILL") {
                let mut state = mod_api::AnimationState::new();
                state.start(0);
                still.apply(&mut root, &state, age);
            }
            apply_attack(&mut root, attack);
            if dead {
                if let Some(l) = living {
                    if let Some(death) = assets.anim("DEATH") {
                        let mut state = mod_api::AnimationState::new();
                        state.start((age - l.death_time).round() as i32);
                        death.apply(&mut root, &state, age);
                    }
                }
            }
        }
        draw.push();
        // 等价 LivingEntityRenderer：翻转到模型坐标并落到脚底
        draw.scale([1.0, -1.0, -1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        if !draw.model_part(&root, self.tex(), 0xFFFF_FFFF) {
            draw.pop();
            return Err(format!("missing model texture {}", self.tex()));
        }
        draw.pop();
        Ok(())
    }
}

// ─────────────────────────── 医疗台 ───────────────────────────
struct MedicineTablePart;

#[mod_api::horizon_part]
impl BlockPart for MedicineTablePart {}

fn nbt_i32(nbt: &Compound, key: &str) -> i32 {
    match nbt.get(&key.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

fn med_recipe_result(input: Option<&ItemStack>, ingredient_id: &str, host: &dyn Host) -> Option<&'static str> {
    let input = input?;
    // Hoppers can bypass menu stack limits. Never replace a multi-item input.
    if input.count() != 1 { return None; }
    let id = input.item().id(host);
    match (id.as_str(), ingredient_id) {
        ("zombie_apocalypse:medicine_vials_water", "minecraft:nether_wart") => {
            Some("zombie_apocalypse:medicine_vials_pure_water")
        }
        ("zombie_apocalypse:medicine_vials_pure_water", "minecraft:golden_apple") => {
            Some("zombie_apocalypse:antibiotics")
        }
        _ => None,
    }
}

fn med_brew_target(ingredient_id: &str) -> i32 {
    match ingredient_id {
        "minecraft:nether_wart" => 5,
        "minecraft:golden_apple" => 10,
        _ => 0,
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for MedicineTablePart {
    fn block_entity_ticks(&self, _host: &dyn Host, e: &mut BlockEntityTicksEvent<'_>) {
        if e.block == "zombie_apocalypse:medicine_table" {
            e.ticks = true;
        }
    }

    fn block_entity_tick(&self, host: &mut dyn ServerHost, e: &mut BlockEntityTickEvent<'_>) {
        if e.entity.id() != "zombie_apocalypse:medicine_table" {
            return;
        }
        let ingredient = e.entity.items.first().and_then(|s| s.clone());
        let ingredient_id = ingredient.as_ref().map(|s| s.item().id(host)).unwrap_or_default();
        let target = med_brew_target(&ingredient_id);
        let mut can_brew = false;
        if target > 0 {
            for i in 2..5 {
                let input = e.entity.items.get(i).and_then(|s| s.as_ref());
                if med_recipe_result(input, &ingredient_id, host).is_some() {
                    can_brew = true;
                    break;
                }
            }
        }
        let mut brew_time = nbt_i32(&e.entity.nbt, "brew_time").max(0);
        let mut brew_target = nbt_i32(&e.entity.nbt, "brew_target").max(0);
        let mut changed = false;
        if can_brew {
            if brew_target != target {
                brew_target = target;
                brew_time = 0;
            }
            brew_time += 1;
            if brew_time >= brew_target {
                brew_time = 0;
                brew_target = 0;
                let mut produced = false;
                for i in 2..5 {
                    let input = e.entity.items.get(i).and_then(Option::as_ref);
                    if let Some(out) = med_recipe_result(input, &ingredient_id, host).and_then(|id| item_stack(host,id)) {
                        e.entity.items[i] = Some(out);
                        produced = true;
                    }
                }
                if !produced { return; }
                if let Some(mut ing) = e.entity.items.first().and_then(|s| s.clone()) {
                    let n = ing.count();
                    if n <= 1 {
                        e.entity.items[0] = None;
                    } else {
                        let _ = ing.set_count(n - 1);
                        e.entity.items[0] = Some(ing);
                    }
                }
            }
            changed = true;
        } else if brew_time != 0 || brew_target != 0 {
            brew_time = 0;
            brew_target = 0;
            changed = true;
        }
        if changed {
            e.entity.nbt.insert("brew_time".into(), Tag::Int(brew_time));
            e.entity.nbt.insert("brew_target".into(), Tag::Int(brew_target));
        }
        let progress = if brew_target > 0 { brew_time * 400 / brew_target } else { 0 };
        if e.entity.data.is_empty() {
            e.entity.data.resize(1, 0);
        }
        if e.entity.data[0] != progress {
            e.entity.data[0] = progress;
            changed = true;
        }
        if changed {
            *e.reply = BlockEntityTickReply::Changed;
        }
    }

    fn screen(&self, _host: &dyn Host, e: &mut ScreenEvent<'_>) -> Option<Screen> {
        if e.block != "zombie_apocalypse:medicine_table" {
            return None;
        }
        // Screen.slots 只列容器自己的槽位；玩家背包由 inventory_x/inventory_y 自动排布
        let slot = |x: f32, y: f32| Some(ScreenSlot { position: [x, y], no_item_icon: None });
        let slots: Vec<Option<ScreenSlot>> = vec![
            slot(79.0, 17.0),
            slot(17.0, 55.0),
            slot(56.0, 55.0),
            slot(79.0, 55.0),
            slot(102.0, 55.0),
        ];
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots,
            inventory_x: 8.0,
            inventory_y: 84.0,
            own_labels: false,
            own_background: false,
            ..Default::default()
        })
    }

    fn screen_draw(&self, _host: &dyn ClientHost, e: &mut ScreenDrawEvent<'_>) {
        if e.block != "zombie_apocalypse:medicine_table" {
            return;
        }
        let [x, y] = e.origin;
        // 引擎已在下方画了普通面板与槽位框；这里覆盖成参考使用的原版酿造台贴图，
        // 再按 data[0]（0~400）画进度箭头与气泡，物品由引擎最后画在最上层。
        let _ = e.draw.sprite(
            "gui/container/brewing_stand",
            [0.0, 0.0, 176.0, 166.0],
            [x, y, 176.0, 166.0],
            None,
        );
        let brew_time = e.data.first().copied().unwrap_or(0).clamp(0, 400) as f32;
        if brew_time > 0.0 {
            let arrow_h = 28.0 * brew_time / 400.0;
            if arrow_h > 0.0 {
                let _ = e.draw.sprite(
                    "gui/container/brewing_stand",
                    [185.0, 0.0, 9.0, arrow_h],
                    [x + 92.0, y + 32.0, 9.0, arrow_h],
                    None,
                );
            }
            let bubble_h = 28.0 * (1.0 - brew_time / 400.0);
            if bubble_h > 0.0 {
                let _ = e.draw.sprite(
                    "gui/container/brewing_stand",
                    [176.0, 0.0, 12.0, bubble_h],
                    [x + 97.0, y + 16.0, 12.0, bubble_h],
                    None,
                );
            }
        }
        // 参考界面固定绘制的燃料槽遮罩（虽然本配方不使用燃料）。
        let _ = e.draw.sprite(
            "gui/container/brewing_stand",
            [176.0, 29.0, 12.0, 18.0],
            [x + 60.0, y + 44.0, 12.0, 18.0],
            None,
        );
    }
}

struct MedicineMenuPart;

#[mod_api::horizon_part]
impl MenuPart for MedicineMenuPart {
    fn menu_slot_rules(&self, host: &dyn Host, e: &mut MenuSlotRulesEvent<'_>) {
        if e.menu != "zombie_apocalypse:medicine_table" {
            return;
        }
        if !matches!(e.container, MenuContainer::Main) {
            return;
        }
        let id = e.stack.item().id(host);
        match e.slot {
            0 => {
                e.may_place = matches!(id.as_str(), "minecraft:nether_wart" | "minecraft:golden_apple");
            }
            2 | 3 | 4 => {
                e.may_place = matches!(
                    id.as_str(),
                    "zombie_apocalypse:medicine_vials_water" | "zombie_apocalypse:medicine_vials_pure_water"
                );
                e.max_stack = 1;
            }
            _ => {}
        }
    }
}

// ─────────────────────────── Mod Hooks ───────────────────────────

#[derive(Default)]
struct ZombieApocalypse;

fn broadcast_swings(host: &mut dyn ServerHost, players: &[PlayerRef]) {
    let swings: Vec<u32> = {
        let mut rt = RUNTIME.lock().unwrap();
        std::mem::take(&mut rt.pending_swings)
    };
    if swings.is_empty() {
        return;
    }
    let token = SWING_TOKEN.lock().unwrap().clone();
    let Some(token) = token else { return };
    for id in swings {
        let Some(entity) = host.entity(id) else { continue };
        let Some(pos) = entity.position(host) else { continue };
        let Some(elevel) = entity.level(host) else { continue };
        for p in players {
            let Some(pp) = p.entity().position(host) else { continue };
            if p.level(host) != Some(elevel) {
                continue;
            }
            let d2 = (pp[0] - pos[0]).powi(2) + (pp[1] - pos[1]).powi(2) + (pp[2] - pos[2]).powi(2);
            if d2 <= 64.0 * 64.0 {
                let _ = token.send(host, *p, &SwingState { entity_id: id as i32 });
            }
        }
    }
}
#[mod_api::horizon_mod]
impl Hooks for ZombieApocalypse {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = registrar.register_setting(SettingSpec::toggle("show_hud", "显示惊变状态", true));
        let _ = registrar.register_setting(SettingSpec::toggle("apocalypse_fog", "末日雾气", true));
        let _ = registrar.register_setting(SettingSpec::toggle("colored_moonlight", "特殊月夜环境色", true));

        let item = registrar.item_key("zombie_apocalypse:medicine_vials");
        registrar.item_part(item, VialPart);

        let med_kind = registrar.block_entity_type("medicine_table").blocks(&["medicine_table"]).build();
        registrar.block_entity_part(&med_kind, MedicineTablePart).expect("medicine table block entity");
        let med_block = registrar.block_key("zombie_apocalypse:medicine_table");
        registrar.block_container(
            &med_block,
            ModContainer {
                slots: 5,
                faces: [vec![0, 2, 3, 4], vec![0, 2, 3, 4], vec![0, 2, 3, 4], vec![0, 2, 3, 4], vec![0, 2, 3, 4], vec![0, 2, 3, 4]],
                inputs: vec![0, 2, 3, 4],
                outputs: vec![],
                menu: Some("zombie_apocalypse:medicine_table".to_owned()),
                facing: None,
            },
        );
        registrar.menu_part("zombie_apocalypse:medicine_table", MedicineMenuPart);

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
        let swing_token = view.play_to_client_typed(
            PayloadId(SWING_CHANNEL.to_owned()),
            |value: SwingState, _cx: &mut dyn IPayloadContext| {
                if value.entity_id >= 0 {
                    let mut swings = CLIENT_SWINGS.lock().unwrap();
                    if swings.len() > 512 {
                        swings.clear();
                    }
                    swings.insert(value.entity_id as u32);
                }
                Ok(())
            },
        );
        *SWING_TOKEN.lock().unwrap() = Some(swing_token);
    }

    fn right_click_block(&self, side: HostSide<'_>, event: &mut RightClickBlockEvent<'_>) -> Flow {
        let HostSide::Server(host) = side else {
            return Flow::Continue;
        };
        if event.click.hand != Hand::Main {
            return Flow::Continue;
        }
        let Some(player) = host.player(event.click.player) else {
            return Flow::Continue;
        };
        let Some(level) = player.level(host) else {
            return Flow::Continue;
        };
        let Some(id) = block_id(host, level, event.click.pos) else {
            return Flow::Continue;
        };
        if id != "zombie_apocalypse:medicine_table" {
            if id.ends_with("_door") || id.ends_with("_trapdoor") || id.ends_with("_fence_gate") ||
                matches!(id.as_str(),"minecraft:chest" | "minecraft:trapped_chest" | "minecraft:barrel" | "minecraft:lever") {
                awareness::noise(player,host,14.0);
            }
            return Flow::Continue;
        }
        if let Some(entity) = host.block_entity(level, event.click.pos) {
            let _ = player.open_menu(host, entity);
        }
        *event.cancellation_result = InteractionResult::Consume;
        Flow::Cancel
    }

    fn register_commands(&self, _host: &mut dyn ServerHost, event: &mut RegisterCommandsEvent<'_>) {
        event.commands.push(Command::new("zombie"));
        event.commands.push(Command::new("zombie lang <lang:text>"));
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

    fn entity_size(&self, host: &dyn Host, event: &mut EntitySizeEvent<'_>) {
        let Some(key) = event.entity.kind(host) else { return };
        let kind = key.id(host);
        let (w, h, eye) = match kind.as_str() {
            "zombie_apocalypse:zombie_001"
            | "zombie_apocalypse:zombie_002"
            | "zombie_apocalypse:zombie_003"
            | "zombie_apocalypse:zombie_004" => (0.8_f32, 2.0_f32, 1.7_f32),
            "zombie_apocalypse:zombie_worms" => (0.6_f32, 0.5_f32, 0.425_f32),
            _ => return,
        };
        event.size[0] = w;
        event.size[1] = h;
        event.size[2] = eye;
    }

    fn build_creative_mode_tab_contents(
        &self,
        host: &mut dyn ClientHost,
        event: &mut BuildCreativeModeTabContentsEvent<'_>,
    ) {
        if event.tab != "minecraft:functional_blocks" {
            return;
        }
        if event.items.iter().any(|s| item_id(host, s) == "zombie_apocalypse:medicine_table") {
            return;
        }
        if let Some(stack) = item_stack(host, "zombie_apocalypse:medicine_table") {
            event.items.push(stack);
        }
    }

    fn run_mod_command(&self, host: &mut dyn ServerHost, event: &mut RunModCommandEvent<'_>) -> Flow {
        let literals = &event.command.literals;
        if literals.first().map(String::as_str) == Some("zombie") {
            let player = match event.source {
                CommandSource::Player { player, .. } => *player,
                _ => {
                    let _ = host.commands().feedback(Text::literal("§7/zombie lang <zh|en|th>"));
                    return Flow::Cancel;
                }
            };
            let uuid = player.uuid();
            let sub = literals.get(1).map(String::as_str).unwrap_or("");
            if sub.is_empty() {
                let lang = player_lang(uuid);
                let msg = format!("§7/zombie lang <zh|en|th> · {}", language_name(&lang));
                let _ = host.commands().feedback(Text::literal(msg));
                return Flow::Cancel;
            }
            if sub == "lang" {
                let arg = match event.command.argument("lang") {
                    Some(CommandArgumentValue::String(v)) => v.to_lowercase(),
                    _ => String::new(),
                };
                if matches!(arg.as_str(), "zh" | "en" | "th") {
                    RUNTIME.lock().unwrap().langs.insert(uuid, arg.clone());
                    let msg = if arg == "zh" { "§a已切换为中文" } else if arg == "th" {
                        "§aเปลี่ยนภาษาเป็นภาษาไทยแล้ว!"
                    } else {
                        "§aLanguage switched to English!"
                    };
                    let _ = host.commands().feedback(Text::literal(msg));
                } else {
                    let _ = host.commands().feedback(Text::literal("§7/zombie lang <zh|en|th>"));
                }
                return Flow::Cancel;
            }
            let _ = host.commands().feedback(Text::literal("§7/zombie lang <zh|en|th>"));
            return Flow::Cancel;
        }
        Flow::Continue
    }

    fn mob_spawn_placement_check(&self, host: &dyn Host, event: &mut MobSpawnPlacementCheckEvent<'_>) {
        if event.reason != SpawnReason::Natural || event.dimension != "minecraft:overworld" { return; }
        let Some(first) = first_spawn_day(event.kind) else { return };
        let Some(time) = event.level.day_time(host) else { return };
        let delayed = event.kind == "zombie_apocalypse:zombie_002"
            && tick_of_day(time) < 12000 && rand_f64() < 0.5;
        if day_from_time(time) < first || delayed {
            *event.result = SpawnCheck::Fail;
        }
        // Preserve vanilla and other mods' placement checks (notably drowned water checks).
        // The independently budgeted surface scheduler handles daytime spawning.
    }

    fn finalize_spawn(&self, _host: &dyn Host, event: &mut FinalizeSpawnEvent<'_>) -> Flow {
        if event.spawn_cancelled {
            return Flow::Continue;
        }
        if event.dimension != "minecraft:overworld" || !matches!(event.reason, SpawnReason::Natural | SpawnReason::Structure) {
            return Flow::Continue;
        }
        if !is_zombie_kind(event.kind) {
            return Flow::Continue;
        }
        let mut rt = RUNTIME.lock().unwrap();
        if rt.pending_clones.len() < 32 {
            rt.pending_clones.push((event.dimension.to_owned(), event.pos, event.reason));
        }
        Flow::Continue
    }

    fn entity_tick_listened(&self, _host: &mut dyn ServerHost, event: &mut mod_api::EntityTickListenedEvent) {
        event.listened = true;
    }

    fn entity_tick_post(&self, host: &mut dyn ServerHost, event: &mut EntityTickPostEvent<'_>) {
        if event.kind == "minecraft:creeper" {
            if !RUNTIME.lock().unwrap().creeper_adjusted.contains(&event.entity) {
                if let Some(living) = host.entity(event.entity).and_then(|e| host.living(e)) {
                    if living.set_attribute_base(host, "minecraft:follow_range", 5.0) {
                        RUNTIME.lock().unwrap().creeper_adjusted.insert(event.entity);
                    }
                }
            }
            return;
        }
        let kind = event.kind;
        if !is_custom_kind(kind) && !is_zombie_kind(kind) {
            return;
        }
        let newly_seen = RUNTIME.lock().unwrap().zombie_ids.insert(event.entity);
        // Attribute changes only occur at stage and moon transitions.
        let refresh = newly_seen || (SERVER_TICK.load(Ordering::Relaxed) + u64::from(event.entity)) % 20 == 0;
        let sunlight_immune = is_custom_kind(kind) || is_zombie_kind(kind);
        if !refresh && !sunlight_immune { return; }
        let Some(entity) = host.entity(event.entity) else {
            RUNTIME.lock().unwrap().zombie_ids.remove(&event.entity);
            return;
        };
        if newly_seen { horde::track_returning(host, entity); }
        if refresh {
            let Some(level) = entity.level(host) else { return };
            let Some(day_time) = level.day_time(host) else { return };
            let day = day_from_time(day_time);
            let stage = stage_for_day(day);
            let seed = level.seed(host).unwrap_or(0);
            let moon = moon_for_day(seed, day);
            let moon_night = is_night(day_time) && moon.is_some();
            if let Some(living) = host.living(entity) {
                update_zombie_attrs(host, entity, living, kind, stage, moon_night, moon);
            }
        }
        if sunlight_immune && entity.is_on_fire(host).unwrap_or(false) && !entity.is_in_lava(host).unwrap_or(false) {
            if let (Some(level),Some(pos)) = (entity.level(host),entity.position(host)) {
                let foot = pos.map(|v| v.floor() as i32);
                let below = [foot[0],foot[1]-1,foot[2]];
                let exposed = host.level("minecraft:overworld") == Some(level)
                    && level.day_time(host).is_some_and(|t| !is_night(t))
                    && level.can_see_sky(host,foot).unwrap_or(false);
                let in_fire = [foot, below].iter().any(|&p| block_id(host,level,p).is_some_and(|id|
                    matches!(id.as_str(), "minecraft:fire" | "minecraft:soul_fire" | "minecraft:magma_block" | "minecraft:campfire" | "minecraft:soul_campfire")));
                if exposed && !in_fire { let _ = entity.extinguish_fire(host); }
            }
        }
    }

    fn living_experience_drop(&self, _host: &mut dyn ServerHost, event: &mut LivingExperienceDropEvent<'_>) -> Flow {
        match event.kind {
            "zombie_apocalypse:zombie_002" => event.amount = 1,
            "zombie_apocalypse:zombie_worms" => event.amount = 2,
            _ => {}
        }
        Flow::Continue
    }

    fn living_drops(&self, host: &mut dyn ServerHost, event: &mut LivingDropsEvent<'_>) -> Flow {
        if !is_custom_kind(event.kind) {
            return Flow::Continue;
        }
        if matches!(event.kind, "zombie_apocalypse:zombie_003" | "zombie_apocalypse:zombie_004") {
            return Flow::Continue;
        }
        let Some(pos) = host.entity(event.entity).and_then(|e| e.position(host))
            .or_else(|| event.drops.first().map(|drop| drop.position)) else {
            return Flow::Continue;
        };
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
            "zombie_worms" => {
                // 参考：实体战利品表 1~2（抢夺 +0~1）+ dropCustomDeathLoot 额外 1~2。
                let looting = looting_level(host, event.source.causing);
                push("zombie_apocalypse:blood_clot", rand_range(1, 2) + rand_range(1, 2) + looting);
            }
            "zombie_001" => {
                push("minecraft:bone", rand_range(1, 3));
                push("minecraft:rotten_flesh", rand_range(1, 2));
                push("zombie_apocalypse:blood_clot", rand_range(1, 2));
            }
            "zombie_002" => {
                push("minecraft:rotten_flesh", rand_range(1, 2));
                push("zombie_apocalypse:blood_clot", 1);
            }
            _ => {}
        }
        if !new_drops.is_empty() {
            // The engine also includes equipment and drops from other mods here.
            event.drops.retain(|drop| {
                let key = drop.stack.item();
                !new_drops.iter().any(|added| added.stack.item() == key)
            });
            event.drops.extend(new_drops);
        }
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
        if event.entity < 0 { return Flow::Continue; }
        let mut rt = RUNTIME.lock().unwrap();
        let attacker_id = attacker as u32;
        if !rt.zombie_ids.contains(&attacker_id) {
            return Flow::Continue;
        }
        if rt.pending_swings.len() < 128 && !rt.pending_swings.contains(&attacker_id) {
            rt.pending_swings.push(attacker_id);
        }
        Flow::Continue
    }

    fn living_damage_post(&self, _host: &mut dyn LevelRandomHost, event: &mut mod_api::LivingDamagePostEvent<'_>) {
        if event.container.health_damage() <= 0.0 { return; }
        let Ok(victim) = u32::try_from(event.entity) else { return };
        let attacker = if event.source.causing != 0 { event.source.causing } else { event.source.direct };
        let mut rt = RUNTIME.lock().unwrap();
        let Some(uuid) = rt.player_entities.get(&victim).copied() else { return };
        awareness::blood(&mut rt, uuid, SERVER_TICK.load(Ordering::Relaxed));
        if attacker > 0 && rt.zombie_ids.contains(&(attacker as u32)) { rt.record_hit(uuid); }
    }

    fn player_destroyed_block(&self, host: &mut dyn ServerHost, _event: &mut mod_api::PlayerDestroyedBlockEvent) {
        if let Some(player) = host.players().acting_player() {
            awareness::noise(player,host,28.0);
        }
    }

    fn entity_place(&self, host: &mut dyn ServerHost, event: &mut mod_api::EntityPlaceEvent) -> Flow {
        if !event.cancelled {
            if let Some(placer) = event.placer {
                if let Some(player) = host.players().server_players().into_iter().find(|p| p.entity().id() == placer.id()) {
                    awareness::noise(player,host,16.0);
                }
            }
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
        if !has_effect(host, living, INFECTION_ID) && !RUNTIME.lock().unwrap().pending_infect.contains(&uuid) {
            return;
        }
        remove_effect(host, living, INFECTION_ID);
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.clear_infection(uuid);
        }
        if let Some(player) = host.player(uuid) {
            let lang = player_lang(uuid);
            let _ = player.action_bar(host, Text::literal(cured_text(&lang)));
        }
    }

    fn potion_brew_pre(&self, host: &mut dyn ServerHost, event: &mut PotionBrewPreEvent<'_>) -> Flow {
        let Some(ingredient) = event.stacks[3].clone() else {
            return Flow::Continue;
        };
        let ing_id = item_id(host, &ingredient);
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
            if input.count() != 1 || item_id(host, &input) != input_id {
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
        event.stacks[3] = ingredient.shrink(1);
        Flow::Cancel
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(event.phase, ServerTickPhase::ServerTickEnd { world_running: true }) {
            return;
        }
        let now = SERVER_TICK.fetch_add(1, Ordering::Relaxed) + 1;
        let players = host.players().server_players();
        if now == 1 || now % 100 == 0 { horde::initialize(host); }
        if players.is_empty() {
            let mut rt = RUNTIME.lock().unwrap();
            rt.player_entities.clear();
            rt.zombie_ids.clear();
            rt.stimuli.clear();
            return;
        }
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.player_entities.clear();
            for p in &players {
                rt.player_entities.insert(p.entity().id(), p.uuid());
            }
        }
        broadcast_swings(host, &players);
        self.tick_infection(host, &players);
        self.tick_outbreaks(host);
        self.tick_pending_clones(host);
        if now % 10 == 0 {
            self.tick_noise(host, &players);
            awareness::tick(host, &players, now);
        }
        if now % 5 == 0 { self.tick_zombies(host, &players, now); }
        if now % 20 == 0 {
            self.tick_day_and_moon(host, &players);
        }
        // 每个世界共用一份尸潮进度。
        horde::tick(host, &players, now);
    }

    fn entity_leave_level(&self, _host: &mut dyn ServerHost, event: &mut mod_api::EntityLeaveLevelEvent<'_>) {
        let id = event.entity;
        if event.kind != "minecraft:player" && event.kind != "minecraft:creeper"
            && !is_custom_kind(event.kind) && !is_zombie_kind(event.kind) { return; }
        let mut rt = RUNTIME.lock().unwrap();
        rt.zombie_ids.remove(&id);
        rt.zombies.remove(&id);
        rt.break_prog.remove(&id);
        rt.jump_cd.remove(&id);
        rt.place_cd.remove(&id);
        rt.creeper_adjusted.remove(&id);
        rt.zombie_worms_boost.remove(&id);
        rt.worms.remove(&id);
        rt.horde.ids.remove(&id);
        if let Some(uuid) = rt.player_entities.remove(&id) { rt.clear_infection(uuid); rt.stimuli.remove(&uuid); }
    }

    fn server_stopping(&self, host: &mut dyn ServerHost, _event: &mut mod_api::ServerStoppingEvent) {
        horde::save_current(host);
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        SERVER_TICK.store(0, Ordering::Relaxed);
        *RUNTIME.lock().unwrap() = Runtime::new();
        *HUD.lock().unwrap() = Some(HudState::inactive());
        CLIENT_SWINGS.lock().unwrap().clear();
        CLIENT_ATTACKS.lock().unwrap().clear();
        WORM_CLIENT.lock().unwrap().clear();
    }

    fn client_level_unload(&self, _host: &mut dyn ClientHost, _event: &mut mod_api::ClientLevelUnloadEvent<'_>) {
        *HUD.lock().unwrap() = Some(HudState::inactive());
        CLIENT_SWINGS.lock().unwrap().clear();
        CLIENT_ATTACKS.lock().unwrap().clear();
        WORM_CLIENT.lock().unwrap().clear();
    }

    fn render_fog(&self, host: &dyn ClientHost, event: &mut mod_api::RenderFogEvent<'_>) {
        environment::render_fog(host,event);
    }

    fn compute_sky_color(&self, host: &dyn ClientHost, event: &mut mod_api::ComputeSkyColorEvent<'_>) {
        environment::sky(host,event);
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
            event.batch.text(&line2, [((width - w2) / 2.0).floor().max(2.0), y], environment::moon_hud_color(&state.moon_name), true);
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

fn pick_horde_kind() -> &'static str {
    let roll = rand_u32() % 100;
    if roll < 7 {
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
    }
}

fn scaled_health(hp: f32, previous: f32, next: f32) -> f32 {
    if previous > 0.0 { (hp / previous).clamp(0.0, 1.0) * next } else { hp.min(next) }
}

fn update_zombie_attrs(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    kind: &str,
    stage: i32,
    moon_night: bool,
    moon: Option<Moon>,
) {
    let moon_code = if moon_night { moon.map(Moon::code).unwrap_or(0) } else { 0 };
    let eid = entity.id();
    let old = RUNTIME.lock().unwrap().zombies.get(&eid).cloned();
    if let Some(old) = &old {
        if old.stage == stage && old.moon == moon_code {
            return;
        }
    }
    let Some(current) = living.health(host).filter(|hp| *hp > 0.0) else { return };
    let previous = living.max_health(host).unwrap_or(current);
    let hp_bonus = old.as_ref().map(|c| c.hp_bonus).unwrap_or_else(|| {
        if entity.tags(host).is_some_and(|tags| tags.iter().any(|t| t == "za_outbreak_boost")) { 20.0 } else { 0.0 }
    });
    if kind == "zombie_apocalypse:zombie_worms" {
        let boosted = hp_bonus > 0.0 || RUNTIME.lock().unwrap().zombie_worms_boost.contains(&eid);
        let hp = if boosted { 15.0 } else { 6.0 };
        living.set_attribute_base(host, "minecraft:max_health", hp);
        living.set_attribute_base(host, "minecraft:attack_damage", 3.0);
        living.set_attribute_base(host, "minecraft:movement_speed", 0.23);
        if old.is_none() {
            living.set_attribute_base(host, "minecraft:follow_range", 16.0);
        }
        let _ = living.set_health(host, scaled_health(current,previous,hp as f32));
    } else {
        let (hp, dmg, spd) = zombie_stats(kind, stage, moon_night, moon);
        let max_hp = hp + hp_bonus as f64;
        living.set_attribute_base(host, "minecraft:max_health", max_hp);
        living.set_attribute_base(host, "minecraft:attack_damage", dmg);
        living.set_attribute_base(host, "minecraft:movement_speed", spd);
        living.set_attribute_base(host, "minecraft:follow_range", if stage >= 7 { 40.0 } else { 36.0 });
        let _ = living.set_health(host, scaled_health(current,previous,max_hp as f32));
        entity.set_glowing(host,stage >= 2);
    }
    RUNTIME.lock().unwrap().zombies.insert(eid, ZombieCache { stage, moon: moon_code, hp_bonus });
}

impl ZombieApocalypse {
    fn tick_infection(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        for p in players {
            let uuid = p.uuid();
            let Some(living) = host.living(p.entity()) else { continue };
            let Some(key) = host.effect_key(INFECTION_ID) else { continue };
            let pending = RUNTIME.lock().unwrap().pending_infect.remove(&uuid);
            if !survival_target(host, *p) {
                RUNTIME.lock().unwrap().clear_infection(uuid);
                continue;
            }
            if pending && living.effect(host, key).is_none() {
                add_effect(host, living, INFECTION_ID, 3600, 0, true);
            }
            let Some(eff) = living.effect(host, key) else {
                let mut rt = RUNTIME.lock().unwrap();
                if rt.infected.contains(&uuid) { rt.clear_infection(uuid); }
                continue;
            };
            RUNTIME.lock().unwrap().infected.insert(uuid);
            let rem = eff.duration;
            if rem <= 1800 {
                let first = RUNTIME.lock().unwrap().infection_warned.insert(uuid);
                if first {
                    let lang = player_lang(uuid);
                    let _ = p.action_bar(host, Text::literal(infection_warning_text(&lang)));
                }
            }
            if rem < 1200 && rem > 1 && rem % 100 == 0 {
                let _ = p.entity().hurt(host, "minecraft:generic", 1.0, None, None);
            }
            if rem <= 1 {
                self.outbreak(host, *p, living);
            }
        }
    }

    fn outbreak(&self, host: &mut dyn ServerHost, player: PlayerRef, living: LivingRef) {
        let Some(pos) = player.entity().position(host) else { return };
        let dim = player
            .dimension(host)
            .map(|d| d.to_string())
            .unwrap_or_else(|| "minecraft:overworld".to_owned());
        remove_effect(host, living, INFECTION_ID);
        {
            let mut rt = RUNTIME.lock().unwrap();
            rt.clear_infection(player.uuid());
            if rt.outbreaks.len() < 32 {
                rt.outbreaks.push_back(Outbreak { player: player.uuid(), level: dim, origin: pos, remaining: 25, attempts: 64 });
            }
        }
        let name = player.name(host).unwrap_or_else(|| "玩家".to_owned());
        for p in host.players().server_players() {
            let lang = player_lang(p.uuid());
            let _ = p.tell(host, Text::literal(infection_spawned_text(&lang, &name)));
        }
    }

    fn tick_outbreaks(&self, host: &mut dyn ServerHost) {
        // At most two attempts across all players per tick, even on blocked terrain.
        for _ in 0..2 {
            let job = RUNTIME.lock().unwrap().outbreaks.pop_front();
            let Some(mut job) = job else { break };
            let Some(player) = host.player(job.player) else { continue };
            if !survival_target(host, player) || !same_dimension(&player, host, &job.level) { continue; }
            let Some(level) = player.level(host) else { continue };
            let kind = match job.remaining {
                1..=5 => "zombie_apocalypse:zombie_worms",
                n if n % 2 == 0 => "zombie_apocalypse:zombie_001",
                _ => "zombie_apocalypse:zombie_002",
            };
            let x = job.origin[0].floor() as i32 + rand_range(-5,5);
            let z = job.origin[2].floor() as i32 + rand_range(-5,5);
            let y = job.origin[1].floor() as i32;
            let valid = level.is_loaded(host,[x,y,z]) && block_collides(host,level,[x,y-1,z])
                && (0..=1).all(|dy| matches!(block_id(host,level,[x,y+dy,z]).as_deref(),
                    Some("minecraft:air" | "minecraft:cave_air")));
            if valid {
                let at = [x as f64 + 0.5,y as f64,z as f64 + 0.5];
                if let Some(id) = host.summon(&job.level,kind,at,Compound::new()) {
                    job.remaining -= 1;
                    if let Some(e) = host.entity(id) {
                        if let (Some(mob), Some(target)) = (host.mob(e), host.living(player.entity())) {
                            let _ = mob.set_target(host, Some(target));
                        }
                        if level.day_time(host).map(day_from_time).unwrap_or(1) >= 41 {
                            let _ = e.add_tag(host, "za_outbreak_boost");
                        }
                    }
                }
            }
            job.attempts -= 1;
            if job.remaining > 0 && job.attempts > 0 { RUNTIME.lock().unwrap().outbreaks.push_back(job); }
        }
    }

    fn tick_pending_clones(&self, host: &mut dyn ServerHost) {
        let pending: Vec<(String, [f64; 3], SpawnReason)> = {
            let mut rt = RUNTIME.lock().unwrap();
            let start = rt.pending_clones.len().saturating_sub(2);
            rt.pending_clones.split_off(start)
        };
        if pending.is_empty() {
            return;
        }
        for (dim, pos, _reason) in pending {
            let Some(level) = host.level(&dim) else { continue };
            let Some(day_time) = level.day_time(host) else { continue };
            let day = day_from_time(day_time);
            if day < 2 || !matches!(level.game_rule(host,"minecraft:spawn_mobs"),Ok(Some(GameRuleValue::Bool(true)))) { continue; }
            let stage = stage_for_day(day);
            let loops = if stage >= 5 { 2 } else { 1 };
            for _ in 0..loops {
                if rand_f64() < 0.15 {
                    let at = [pos[0] + (rand_f64() - 0.5) * 2.0, pos[1], pos[2] + (rand_f64() - 0.5) * 2.0];
                    let _ = host.summon(&dim, "minecraft:zombie", at, Compound::new());
                }
                if rand_u32() % 3 == 0 {
                    let at = [pos[0] + (rand_f64() * 2.0 - 1.0), pos[1], pos[2] + (rand_f64() * 2.0 - 1.0)];
                    if let Some(id) = host.summon(&dim, "zombie_apocalypse:zombie_worms", at, Compound::new()) {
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

    fn noise_radius(host: &dyn Host, player: PlayerRef) -> f64 {
        let leather_boots = host
            .living(player.entity())
            .and_then(|l| l.equipment(host, EquipmentSlot::Feet))
            .map(|s| s.item().id(host) == "minecraft:leather_boots")
            .unwrap_or(false);
        if leather_boots { 10.0 } else { 20.0 }
    }

    fn tick_noise(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        for p in players {
            if !survival_target(host, *p) { continue; }
            let using = host
                .living(p.entity())
                .and_then(|l| l.used_item_hand(host))
                .is_some();
            let sprinting = p.entity().is_sprinting(host).unwrap_or(false);
            if using || sprinting {
                let radius = Self::noise_radius(host, *p);
                awareness::noise(*p,host,radius);
            }
        }
        // 新出现的箭矢/三叉戟由玩家射出时，按射手噪音半径吸引附近丧尸
        let mut fresh: Vec<(u32, [f64; 3], PlayerRef)> = Vec::new();
        let mut current: HashSet<u32> = HashSet::new();
        for p in players {
            if !survival_target(host,*p) || !same_dimension(p,host,"minecraft:overworld") { continue; }
            let Some(level) = p.level(host) else { continue };
            let Some(pp) = p.entity().position(host) else { continue };
            let min = [pp[0] - 40.0, pp[1] - 40.0, pp[2] - 40.0];
            let max = [pp[0] + 40.0, pp[1] + 40.0, pp[2] + 40.0];
            for e in level.entities_in(host, min, max).unwrap_or_default() {
                let Some(kind) = entity_kind(host, e) else { continue };
                if !matches!(kind.as_str(), "minecraft:arrow" | "minecraft:spectral_arrow" | "minecraft:trident") {
                    continue;
                }
                let eid = e.id();
                if !current.insert(eid) { continue; }
                if RUNTIME.lock().unwrap().seen_projectiles.contains(&eid) {
                    continue;
                }
                let Some(owner) = host.projectile(e).and_then(|proj| proj.owner(host)) else { continue };
                let Some(shooter) = players.iter().find(|q| q.entity().id() == owner.id()) else { continue };
                if !survival_target(host,*shooter) { continue; }
                if let Some(pos) = shooter.entity().position(host) {
                    fresh.push((eid, pos, *shooter));
                }
            }
        }
        RUNTIME.lock().unwrap().seen_projectiles = current;
        for (_eid, _pos, shooter) in fresh {
            awareness::noise(shooter,host,36.0);
        }
    }

    fn tick_zombies(&self, host: &mut dyn ServerHost, players: &[PlayerRef], now: u64) {
        let mut seen: HashSet<u32> = HashSet::new();
        let targets: Vec<_> = players.iter().copied().filter(|p| survival_target(host, *p))
            .filter_map(|p| Some((p, p.level(host)?, p.entity().position(host)?))).collect();
        for &(_, level, pp) in &targets {
            let Some(day_time) = level.day_time(host) else { continue };
            let stage = stage_for_day(day_from_time(day_time));
            let grief = stage >= 4 && mob_griefing(host, level);
            let min = [pp[0] - 28.0, pp[1] - 16.0, pp[2] - 28.0];
            let max = [pp[0] + 28.0, pp[1] + 16.0, pp[2] + 28.0];
            let Some(entities) = level.entities_in(host, min, max) else { continue };
            for e in entities {
                if !seen.insert(e.id()) || !RUNTIME.lock().unwrap().zombie_ids.contains(&e.id()) {
                    continue;
                }
                let Some(kind) = entity_kind(host, e) else { continue };
                let worm = kind == "zombie_apocalypse:zombie_worms";
                if !worm && !is_zombie_kind(&kind) {
                    continue;
                }
                let Some(pos) = e.position(host) else { continue };
                let mut nearest: Option<(f64, [f64; 3], PlayerRef)> = None;
                for &(other, other_level, op) in &targets {
                    if other_level != level { continue; }
                    let d2 = (op[0] - pos[0]).powi(2) + (op[1] - pos[1]).powi(2) + (op[2] - pos[2]).powi(2);
                    if d2 <= 16.0 * 16.0 && nearest.as_ref().is_none_or(|n| d2 < n.0) {
                        nearest = Some((d2, op, other));
                    }
                }
                if worm {
                    self.update_worm(host,e,pos,nearest,now);
                    continue;
                }
                let Some((_d2, ppos, target_player)) = nearest else {
                    RUNTIME.lock().unwrap().break_prog.remove(&e.id());
                    continue;
                };

                // 阶段 4+ 拆块
                if grief {
                    self.zombie_break_block(host, level, e, pos, ppos, stage, now);
                } else {
                    RUNTIME.lock().unwrap().break_prog.remove(&e.id());
                }

                // 第六阶段开始垫方块。
                if grief && stage >= 6 && ppos[1] - pos[1] >= 2.0 {
                    self.zombie_place_block(host, level, e, pos, ppos, now);
                }

                // 阶段 7+ 高跳
                if stage >= 7 && e.on_ground(host).unwrap_or(false) {
                    self.zombie_high_jump(host, level, e, pos, ppos, now);
                }

                // 锁定附近玩家（参考原版 AI 自动追击，这里轻量辅助）
                if let (Some(mob), Some(living_target)) = (host.mob(e), host.living(target_player.entity())) {
                    if !mob.target(host).is_some_and(|t| t.entity().is_alive(host).unwrap_or(false)) {
                        let _ = mob.set_target(host, Some(living_target));
                    }
                }
            }
        }
    }

    fn update_worm(&self, host: &mut dyn ServerHost, e: EntityRef, pos: [f64; 3], nearest: Option<(f64, [f64; 3], PlayerRef)>, now: u64) {
        let mut st = RUNTIME.lock().unwrap().worms.get(&e.id()).copied().unwrap_or_default();
        if let Some((d2, ppos, player)) = nearest {
            if let (Some(mob), Some(pl)) = (host.mob(e), host.living(player.entity())) {
                let _ = mob.set_target(host, Some(pl));
            }
            if !st.emerged {
                if st.timer <= 0 {
                    st.emerged = true;
                    let _ = e.set_invisible(host, false);
                    let _ = e.play_sound(host, "minecraft:entity.silverfish.ambient", 1.0, 1.0);
                } else {
                    st.timer = st.timer.saturating_sub(5);
                }
                RUNTIME.lock().unwrap().worms.insert(e.id(),st);
                return;
            }
            // 只在玩家背对时从 2 格内扑跳
            if d2 < 4.0 && now >= st.pounce_cd {
                let facing_away = player
                    .entity()
                    .rotation(host)
                    .map(|r| {
                        let yaw = (r[0] as f64).to_radians();
                        let pitch = (r[1] as f64).to_radians();
                        let look = [-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos()];
                        let dx = pos[0] - ppos[0];
                        let dy = (pos[1] + 0.25) - (ppos[1] + 1.62);
                        let dz = pos[2] - ppos[2];
                        let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1.0e-6);
                        look[0] * dx / len + look[1] * dy / len + look[2] * dz / len
                    })
                    .unwrap_or(1.0);
                if facing_away < 0.0 {
                    let dx = ppos[0] - pos[0];
                    let dz = ppos[2] - pos[2];
                    let len = (dx * dx + dz * dz).sqrt().max(1.0e-6);
                    st.pounce_cd = now.saturating_add(10);
                    let _ = e.set_velocity(host, [dx / len * 0.4, 0.2, dz / len * 0.4]);
                }
            }
        } else {
            if let Some(mob) = host.mob(e) {
                let _ = mob.set_target(host, None);
            }
            if st.emerged {
                st.emerged = false;
                st.timer = 20;
                let _ = e.set_invisible(host, true);
            } else if st.timer > 0 {
                st.timer = st.timer.saturating_sub(5);
            }
        }
        RUNTIME.lock().unwrap().worms.insert(e.id(),st);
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
        ppos: [f64; 3],
        stage: i32,
        _now: u64,
    ) {
        // 参考 findBlockingWallTowards：朝目标玩家方向找正前方 1 格的两格高墙。
        let dx = ppos[0].floor() as i32 - pos[0].floor() as i32;
        let dz = ppos[2].floor() as i32 - pos[2].floor() as i32;
        let foot = pos.map(|v| v.floor() as i32);
        let mut dirs = [(dx.signum(),0),(0,dz.signum())];
        if dz.abs() > dx.abs() { dirs.swap(0,1); }
        let wall = dirs.into_iter().filter(|&(sx,sz)| sx != 0 || sz != 0).find_map(|(sx,sz)| {
            let base = [foot[0]+sx,foot[1],foot[2]+sz];
            let above = [base[0],base[1]+1,base[2]];
            if !level.is_loaded(host,base) || !level.is_loaded(host,above) { return None; }
            // A head-height overhang prevents passage too. After the bottom block
            // is destroyed, finish the top one instead of leaving the path blocked.
            let candidate = if is_true_wall(host,level,base) && block_collides(host,level,above) {
                base
            } else if !block_collides(host,level,base) && is_true_wall(host,level,above) {
                above
            } else { return None };
            let state = level.block_state(host,candidate)?;
            let d2: f64 = candidate.into_iter().zip(pos).map(|(b,p)|(b as f64+0.5-p).powi(2)).sum();
            (d2 <= 5.0).then_some((candidate,state))
        });
        let eid = entity.id();
        let Some((at,state)) = wall else {
            RUNTIME.lock().unwrap().break_prog.remove(&eid);
            return;
        };
        let hardness = host.block_states().destroy_speed(state).unwrap_or(5.0);
        let need = (if stage >= 7 { 40 } else { 100 }) + (hardness.clamp(0.0,5.0)*12.0) as i32;
        let done = {
            let mut rt = RUNTIME.lock().unwrap();
            let entry = rt.break_prog.entry(eid).or_insert((at,state,0));
            if entry.0 != at || entry.1 != state { *entry = (at,state,0); }
            entry.2 += 5;
            entry.2 >= need
        };
        if done {
            // Recheck the state before changing the world. Protected blocks and
            // block entities are excluded by is_true_wall.
            if level.block_state(host,at) == Some(state) && is_true_wall(host,level,at) {
                let _ = level.destroy_block_with_entity(host,at,false,Some(entity),None,false);
            }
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
        if (ppos[0] - pos[0]).powi(2) + (ppos[1] - pos[1]).powi(2) + (ppos[2] - pos[2]).powi(2) > 12.0 * 12.0 {
            return;
        }
        let eid = entity.id();
        let cd = RUNTIME.lock().unwrap().place_cd.get(&eid).copied().unwrap_or(0);
        if now < cd {
            return;
        }
        let foot = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
        let below = [foot[0], foot[1] - 1, foot[2]];
        if !entity.on_ground(host).unwrap_or(false)
            || !level.is_loaded(host,foot)
            || !matches!(block_id(host, level, foot).as_deref(), Some("minecraft:air" | "minecraft:cave_air"))
            || block_collides(host, level, [foot[0],foot[1]+1,foot[2]])
            || block_collides(host, level, [foot[0],foot[1]+2,foot[2]])
            || !block_collides(host, level, below) {
            return;
        }
        let Some(cobble) = host.block_state_id("minecraft:cobblestone") else { return };
        let Some(previous) = level.block_state(host,foot) else { return };
        let flags = BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS;
        if level.set_block(host, foot, cobble, flags).is_ok() {
            if !entity.teleport_to(host, [pos[0], pos[1] + 1.0, pos[2]], None)
                && level.block_state(host,foot) == Some(cobble) {
                let _ = level.set_block(host,foot,previous,flags);
            }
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
            && !block_collides(host, level, [above2[0],above2[1]+1,above2[2]])
            && !block_collides(host, level, [base[0]-sx,base[1]+2,base[2]-sz])
        {
            let _ = entity.set_velocity(host, [sx as f64 * 0.26, 0.76, sz as f64 * 0.26]);
            RUNTIME.lock().unwrap().jump_cd.insert(eid, now.saturating_add(20));
        }
    }

    fn tick_day_and_moon(&self, host: &mut dyn ServerHost, players: &[PlayerRef]) {
        let Some(level) = host.level("minecraft:overworld") else { return };
        let Some(day_time) = level.day_time(host) else { return };
        let is_overworld = players.iter().any(|p| same_dimension(p, host, "minecraft:overworld"));
        let day = day_from_time(day_time);
        let tod = tick_of_day(day_time);
        let seed = level.seed(host).unwrap_or(0);
        let stage = stage_for_day(day);
        let today_moon = moon_for_day(seed, day);
        let night = is_night(day_time);

        let mut announce: Vec<Notice> = Vec::new();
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
                    if rt.last_warn_night != day && calculate_moon(seed, day + 1).is_some() {
                        rt.last_warn_night = day;
                        need_warn = true;
                    }
                }
                if need_daily {
                    announce.push(Notice::Daily(day, stage));
                }
                if need_warn {
                    if let Some(m) = moon_for_day(seed, day + 1) {
                        announce.push(Notice::MoonWarn(m));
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
                        announce.push(Notice::MoonRise(m));
                        for p in players {
                            if !same_dimension(p, host, "minecraft:overworld") {
                                continue;
                            }
                            if let Some(living) = host.living(p.entity()) {
                                match m {
                                    Moon::Green => add_effect(host, living, "minecraft:luck", (24000 - tod as i32).max(1), 0, true),
                                    Moon::Blue => add_effect(host, living, "minecraft:night_vision", (24000 - tod as i32).max(1), 0, true),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
            }
        }
        for n in announce {
            for p in players {
                let lang = player_lang(p.uuid());
                let _ = p.tell(host, Text::literal(notice_text(n, &lang)));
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

}
