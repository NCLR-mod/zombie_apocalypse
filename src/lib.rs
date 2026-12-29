//! 惊变一百天 —— 服务端按世界天数推进丧尸进化、血月与尸潮，客户端显示状态栏。

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

use horizon_core::nbt::{Compound, Tag};
use mod_api::{
    ActiveEffect, ClientHost, Command, CommandArgumentValue, CommandSource, EntityTickPostEvent,
    EquipmentSlot, Flow, GuiRenderPostEvent, Host, HostSide, Hooks, IPayloadContext, Identifier,
    ItemStack, LivingDeathEvent, LivingEntityUseItemFinishEvent, LivingRef,
    MobSpawnPlacementCheckEvent, PayloadCodec, PayloadId, PlayerRef, RegisterCommandsEvent,
    Registrar, RegistrationContext, RunModCommandEvent, ServerHost, ServerStoppedEvent,
    ServerTickEvent, ServerTickPhase, SettingSpec, SpawnCheck, SpawnReason, Text, ToClient,
};

const HUD_CHANNEL: &str = "zombie_apocalypse:hud";

// ─────────────────────────── 状态数据 ───────────────────────────

#[derive(Clone, Debug, PayloadCodec)]
struct HudState {
    active: bool,
    day: i32,
    stage: i32,
    stage_name: String,
    moon_name: String,
    moon_night: bool,
}

impl HudState {
    fn inactive() -> Self {
        Self {
            active: false,
            day: 1,
            stage: 0,
            stage_name: String::new(),
            moon_name: String::new(),
            moon_night: false,
        }
    }
}

#[derive(Clone, Copy)]
struct ZombieState {
    stage: u8,
    moon_code: u8,
    last_fire: u64,
    last_infect: u64,
    last_tp: u64,
}

impl Default for ZombieState {
    fn default() -> Self {
        Self {
            stage: 255,
            moon_code: 255,
            last_fire: 0,
            last_infect: 0,
            last_tp: 0,
        }
    }
}

#[derive(Default)]
struct Runtime {
    last_day: Option<i64>,
    zombies: HashMap<u32, ZombieState>,
    infected: HashMap<u128, u64>,
    infect_cd: HashMap<u128, u64>,
    horde_cd: HashMap<u128, u64>,
}

static RUNTIME: LazyLock<Mutex<Runtime>> = LazyLock::new(|| Mutex::new(Runtime::default()));
static SERVER_TICK: AtomicU64 = AtomicU64::new(0);
static RNG: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
static HUD_TOKEN: Mutex<Option<ToClient<HudState>>> = Mutex::new(None);
static HUD: Mutex<Option<HudState>> = Mutex::new(None);

fn rand_u32() -> u32 {
    let mut x = RNG.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^= x >> 33;
    x as u32
}

// ─────────────────────────── 天数与阶段 ───────────────────────────

fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("minecraft:").unwrap_or(kind)
}

fn is_zombie_kind(kind: &str) -> bool {
    matches!(
        short_kind(kind),
        "zombie" | "husk" | "drowned" | "zombie_villager"
    )
}

fn is_blocked_monster(kind: &str) -> bool {
    matches!(
        short_kind(kind),
        "skeleton"
            | "stray"
            | "bogged"
            | "spider"
            | "cave_spider"
            | "enderman"
            | "witch"
            | "slime"
            | "magma_cube"
            | "silverfish"
            | "endermite"
            | "phantom"
            | "pillager"
            | "vindicator"
            | "evoker"
            | "illusioner"
            | "ravager"
            | "guardian"
            | "elder_guardian"
            | "wither_skeleton"
            | "wither"
            | "blaze"
            | "ghast"
            | "piglin"
            | "piglin_brute"
            | "zombified_piglin"
            | "hoglin"
            | "zoglin"
            | "breeze"
            | "creaking"
            | "giant"
    )
}

fn day_from_time(day_time: i64) -> i64 {
    day_time.div_euclid(24000) + 1
}

fn tier_for_day(day: i64) -> u8 {
    match day {
        ..=9 => 0,
        10..=19 => 1,
        20..=29 => 2,
        30..=39 => 3,
        40..=49 => 4,
        50..=59 => 5,
        60..=69 => 6,
        70..=79 => 7,
        80..=89 => 8,
        90..=99 => 9,
        _ => 10,
    }
}

fn stage_name(stage: u8) -> &'static str {
    match stage {
        0 => "潜伏",
        1 => "觉醒",
        2 => "结群",
        3 => "铁甲",
        4 => "武装",
        5 => "跳击",
        6 => "疾行",
        7 => "不朽",
        8 => "重装",
        9 => "自爆",
        _ => "终焉",
    }
}

fn is_night_time(day_time: i64) -> bool {
    let tod = day_time.rem_euclid(24000);
    (13000..=23000).contains(&tod)
}

// ─────────────────────────── 血月 ───────────────────────────

#[derive(Clone, Copy, PartialEq, Eq)]
enum MoonKind {
    Red,
    Yellow,
    Green,
    Blue,
}

impl MoonKind {
    fn code(self) -> u8 {
        match self {
            Self::Red => 1,
            Self::Yellow => 2,
            Self::Green => 3,
            Self::Blue => 4,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Red => "红月",
            Self::Yellow => "黄月",
            Self::Green => "绿月",
            Self::Blue => "蓝月",
        }
    }
    fn desc(self) -> &'static str {
        match self {
            Self::Red => "当晚丧尸更强",
            Self::Yellow => "当晚丧尸变弱",
            Self::Green => "玩家获得幸运",
            Self::Blue => "玩家获得夜视",
        }
    }
}

fn hash32(mut x: u32) -> u32 {
    x = x.wrapping_add(0x9E37_79B9);
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb_352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// 第一轮血月固定在第 10 天，之后间隔 8~10 天，四色轮流出现。
fn moon_for_day(day: i64) -> Option<MoonKind> {
    if day < 10 {
        return None;
    }
    let mut d = 10i64;
    let mut index = 0u32;
    while d < day {
        index = index.wrapping_add(1);
        d += 8 + (hash32(index) % 3) as i64;
    }
    if d == day {
        Some(match index % 4 {
            0 => MoonKind::Red,
            1 => MoonKind::Yellow,
            2 => MoonKind::Green,
            _ => MoonKind::Blue,
        })
    } else {
        None
    }
}

fn moon_factor(day: i64, moon_night: bool) -> (f64, f64) {
    if !moon_night {
        return (1.0, 1.0);
    }
    match moon_for_day(day) {
        Some(MoonKind::Red) => (1.35, 1.35),
        Some(MoonKind::Yellow) => (0.75, 0.7),
        _ => (1.0, 1.0),
    }
}

// ─────────────────────────── 玩家/实体辅助 ───────────────────────────

fn item_stack(host: &dyn Host, id: &str) -> Option<ItemStack> {
    let identifier = Identifier::parse(id).ok()?;
    let key = host.item_key(&identifier)?;
    ItemStack::new(key, 1)
}

fn add_effect(
    host: &mut dyn ServerHost,
    living: LivingRef,
    effect_id: &str,
    ticks: i32,
    amplifier: i32,
    show_icon: bool,
) {
    if let Some(key) = host.effect_key(effect_id) {
        let effect = ActiveEffect::new(key, ticks, amplifier, true, false, show_icon);
        let _ = living.add_effect(host, &effect);
    }
}

fn remove_effect(host: &mut dyn ServerHost, living: LivingRef, effect_id: &str) {
    if let Some(key) = host.effect_key(effect_id) {
        let _ = living.remove_effect(host, key);
    }
}

fn equip(host: &mut dyn ServerHost, living: LivingRef, slot: EquipmentSlot, id: &str) {
    let stack = item_stack(host, id);
    let _ = living.set_equipment(host, slot, stack);
}

fn apply_zombie_look(
    host: &mut dyn ServerHost,
    living: LivingRef,
    stage: u8,
) {
    // 盔甲与武器：20 天皮革，30 天铁甲盾牌，50 天钻石，70 天下界合金。
    let (helmet, chest, legs, feet, weapon, shield) = if stage >= 7 {
        (
            "minecraft:netherite_helmet",
            "minecraft:netherite_chestplate",
            "minecraft:netherite_leggings",
            "minecraft:netherite_boots",
            "minecraft:netherite_sword",
            true,
        )
    } else if stage >= 5 {
        (
            "minecraft:diamond_helmet",
            "minecraft:diamond_chestplate",
            "minecraft:diamond_leggings",
            "minecraft:diamond_boots",
            "minecraft:diamond_sword",
            true,
        )
    } else if stage >= 3 {
        (
            "minecraft:iron_helmet",
            "minecraft:iron_chestplate",
            "minecraft:iron_leggings",
            "minecraft:iron_boots",
            "minecraft:iron_sword",
            true,
        )
    } else if stage >= 2 {
        (
            "minecraft:leather_helmet",
            "minecraft:leather_chestplate",
            "minecraft:leather_leggings",
            "minecraft:leather_boots",
            "minecraft:stone_sword",
            false,
        )
    } else {
        ("", "", "", "", "", false)
    };

    if helmet.is_empty() {
        for slot in [
            EquipmentSlot::Head,
            EquipmentSlot::Chest,
            EquipmentSlot::Legs,
            EquipmentSlot::Feet,
            EquipmentSlot::MainHand,
            EquipmentSlot::OffHand,
        ] {
            let _ = living.set_equipment(host, slot, None);
        }
        return;
    }
    equip(host, living, EquipmentSlot::Head, helmet);
    equip(host, living, EquipmentSlot::Chest, chest);
    equip(host, living, EquipmentSlot::Legs, legs);
    equip(host, living, EquipmentSlot::Feet, feet);
    equip(host, living, EquipmentSlot::MainHand, weapon);
    if shield {
        equip(host, living, EquipmentSlot::OffHand, "minecraft:shield");
    } else {
        let _ = living.set_equipment(host, EquipmentSlot::OffHand, None);
    }
}

fn apply_zombie_buffs(
    host: &mut dyn ServerHost,
    living: LivingRef,
    stage: u8,
    day: i64,
    moon_night: bool,
) {
    let (health_mul, damage_mul) = moon_factor(day, moon_night);
    let max_health = (20.0 + f64::from(stage) * 10.0) * health_mul;
    let attack = (3.0 + f64::from(stage) * 0.8) * damage_mul;
    let speed = (0.23 + f64::from(stage) * 0.014 + if moon_night { 0.0 } else { 0.0 }).clamp(0.23, 0.40);
    let _ = living.set_attribute_base(host, "minecraft:max_health", max_health);
    let _ = living.set_health(host, max_health as f32);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", attack);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", speed);

    apply_zombie_look(host, living, stage);

    // 从第 2 天起丧尸不怕阳光（持续刷新抗火）。
    add_effect(host, living, "minecraft:fire_resistance", 400, 0, false);
    if stage >= 5 {
        add_effect(host, living, "minecraft:jump_boost", 300, 1, false);
    }
    if stage >= 7 {
        add_effect(host, living, "minecraft:fire_resistance", 600, 0, false);
    }
    if stage >= 9 {
        add_effect(host, living, "minecraft:strength", 300, 1, false);
    }
}

fn apply_infection_symptoms(host: &mut dyn ServerHost, player: PlayerRef) {
    let entity = player.entity();
    if let Some(living) = host.living(entity) {
        add_effect(host, living, "minecraft:hunger", 120, 0, false);
        add_effect(host, living, "minecraft:weakness", 120, 0, false);
    }
}

// ─────────────────────────── 钩子实现 ───────────────────────────

#[derive(Default)]
struct ZombieApocalypse;

#[mod_api::horizon_mod]
impl Hooks for ZombieApocalypse {
    fn register(&self, registrar: &mut dyn Registrar, _cx: &RegistrationContext) {
        let _ = registrar.register_setting(SettingSpec::toggle(
            "show_hud",
            "显示惊变状态",
            true,
        ));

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

    fn register_commands(
        &self,
        _host: &mut dyn ServerHost,
        event: &mut RegisterCommandsEvent<'_>,
    ) {
        event.commands.push(Command::new("jibian info"));
        event.commands.push(Command::new("jibian setday <day:integer>"));
    }

    fn run_mod_command(
        &self,
        host: &mut dyn ServerHost,
        event: &mut RunModCommandEvent<'_>,
    ) -> Flow {
        let literals = &event.command.literals;
        if literals.first().map(String::as_str) != Some("jibian") {
            return Flow::Continue;
        }
        let sub = literals.get(1).map(String::as_str).unwrap_or("");
        let player = match event.source {
            CommandSource::Player { player, .. } => *player,
            _ => {
                let _ = host
                    .commands()
                    .feedback(Text::literal("请在游戏内以玩家身份执行 /jibian。"));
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
        let stage = tier_for_day(day);
        let moon = moon_for_day(day);
        let night = is_night_time(day_time);

        match sub {
            "info" => {
                let moon_msg = match moon {
                    Some(m) => format!(
                        "{}{}（{}）",
                        if night { "血月之夜：" } else { "今晚血月：" },
                        m.name(),
                        m.desc()
                    ),
                    None => "今晚无血月".to_owned(),
                };
                let msg = format!(
                    "惊变一百天：第 {} 天，阶段「{}」，{}",
                    day,
                    stage_name(stage),
                    moon_msg
                );
                let _ = host.commands().feedback(Text::literal(msg));
            }
            "setday" => {
                let Some(CommandArgumentValue::Integer(target_day)) =
                    event.command.argument("day")
                else {
                    let _ = host
                        .commands()
                        .feedback(Text::literal("用法：/jibian setday <天数>"));
                    return Flow::Cancel;
                };
                if player.permission_level(host).unwrap_or(0) < 2 {
                    let _ = host
                        .commands()
                        .feedback(Text::literal("需要管理员权限才能修改天数。"));
                    return Flow::Cancel;
                }
                let target = i64::from((*target_day).clamp(1, 100_000));
                let tod = day_time.rem_euclid(24000);
                let new_time = (target - 1) * 24000 + tod;
                if level.set_clock_time(host, new_time) {
                    RUNTIME.lock().unwrap().last_day = Some(target);
                    let _ = host.commands().feedback(Text::literal(format!(
                        "已将世界日期设为第 {} 天（阶段「{}」）。",
                        target,
                        stage_name(tier_for_day(target))
                    )));
                } else {
                    let _ = host
                        .commands()
                        .feedback(Text::literal("修改天数失败：当前维度没有可设置的主世界时钟。"));
                }
            }
            _ => {
                let _ = host.commands().feedback(Text::literal(
                    "用法：/jibian info 或 /jibian setday <天数>",
                ));
            }
        }
        Flow::Cancel
    }

    fn mob_spawn_placement_check(
        &self,
        host: &dyn Host,
        event: &mut MobSpawnPlacementCheckEvent<'_>,
    ) {
        if !matches!(event.reason, SpawnReason::Natural) {
            return;
        }
        let day = event
            .level
            .day_time(host)
            .map(day_from_time)
            .unwrap_or(1);
        if is_zombie_kind(event.kind) {
            if day <= 1 {
                *event.result = SpawnCheck::Fail;
            } else {
                // 跳过光照检查：丧尸白天也能自然刷新。
                *event.result = SpawnCheck::Succeed;
            }
        } else if is_blocked_monster(event.kind) {
            *event.result = SpawnCheck::Fail;
        }
    }

    fn entity_tick_post(
        &self,
        host: &mut dyn ServerHost,
        event: &mut EntityTickPostEvent<'_>,
    ) {
        if !is_zombie_kind(event.kind) {
            return;
        }
        let now = SERVER_TICK.load(Ordering::Relaxed);
        if now == 0 {
            return;
        }
        let Some(level) = host.level(event.dimension) else {
            return;
        };
        let Some(day_time) = level.day_time(host) else {
            return;
        };
        let day = day_from_time(day_time);
        if day <= 1 {
            return;
        }
        let Some(entity) = host.entity(event.entity) else {
            return;
        };
        let Some(living) = host.living(entity) else {
            return;
        };
        let Some(pos) = entity.position(host) else {
            return;
        };

        let stage = tier_for_day(day);
        let night = is_night_time(day_time);
        let moon_night = night && moon_for_day(day).is_some();
        let moon_code = if moon_night {
            moon_for_day(day).map(|m| m.code()).unwrap_or(0)
        } else {
            0
        };

        let existing = RUNTIME.lock().unwrap().zombies.get(&event.entity).copied();
        let mut state = existing.unwrap_or_default();
        let restage = state.stage != stage || state.moon_code != moon_code;
        if restage {
            apply_zombie_buffs(host, living, stage, day, moon_night);
            state.stage = stage;
            state.moon_code = moon_code;
            state.last_fire = now;
        }

        // 定期补抗火，确保白天不燃烧受伤。
        if now >= state.last_fire.saturating_add(120) {
            add_effect(host, living, "minecraft:fire_resistance", 400, 0, false);
            state.last_fire = now;
        }

        // 70 天起：末影传送接近玩家。
        if stage >= 7 && now >= state.last_tp.saturating_add(100) {
            state.last_tp = now;
            if rand_u32() % 18 == 0 {
                let players = host.players().server_players();
                let mut target: Option<(PlayerRef, [f64; 3])> = None;
                let mut best = 28.0f64 * 28.0;
                for p in players {
                    let same_dim = p
                        .dimension(host)
                        .map(|d| d.to_string() == event.dimension)
                        .unwrap_or(false);
                    if !same_dim {
                        continue;
                    }
                    if let Some(pp) = p.entity().position(host) {
                        let d2 = (pp[0] - pos[0]).powi(2)
                            + (pp[1] - pos[1]).powi(2)
                            + (pp[2] - pos[2]).powi(2);
                        if d2 > 36.0 && d2 < best {
                            best = d2;
                            target = Some((p, pp));
                        }
                    }
                }
                if let Some((_, pp)) = target {
                    let dx = pos[0] - pp[0];
                    let dz = pos[2] - pp[2];
                    let len = (dx * dx + dz * dz).sqrt().max(0.001);
                    let tp = [pp[0] + dx / len * 2.5, pp[1], pp[2] + dz / len * 2.5];
                    let _ = entity.teleport_to(host, tp, None);
                }
            }
        }

        // 丧尸近身感染玩家。
        if now >= state.last_infect.saturating_add(10) {
            state.last_infect = now;
            let players = host.players().server_players();
            let mut hit: Option<PlayerRef> = None;
            for p in players {
                let same_dim = p
                    .dimension(host)
                    .map(|d| d.to_string() == event.dimension)
                    .unwrap_or(false);
                if !same_dim {
                    continue;
                }
                if let Some(pp) = p.entity().position(host) {
                    let d2 = (pp[0] - pos[0]).powi(2)
                        + (pp[1] - pos[1]).powi(2)
                        + (pp[2] - pos[2]).powi(2);
                    if d2 <= 2.4 * 2.4 {
                        hit = Some(p);
                        break;
                    }
                }
            }
            if let Some(p) = hit {
                let uuid = p.uuid();
                let cd = RUNTIME
                    .lock()
                    .unwrap()
                    .infect_cd
                    .get(&uuid)
                    .copied()
                    .unwrap_or(0);
                if now >= cd && rand_u32() % 100 < 12 {
                    {
                        let mut rt = RUNTIME.lock().unwrap();
                        rt.infect_cd.insert(uuid, now.saturating_add(80));
                        rt.infected.insert(uuid, now.saturating_add(1200));
                    }
                    apply_infection_symptoms(host, p);
                    let _ = p.tell(
                        host,
                        Text::literal("你被丧尸感染了！60 秒内吃金苹果可以治愈。"),
                    );
                }
            }
        }

        RUNTIME.lock().unwrap().zombies.insert(event.entity, state);
    }

    fn living_entity_use_item_finish(
        &self,
        host: HostSide<'_>,
        event: &mut LivingEntityUseItemFinishEvent<'_>,
    ) {
        let HostSide::Server(host) = host else {
            return;
        };
        let item_id = event.stack.item().id(host);
        if !item_id.ends_with("golden_apple") {
            return;
        }
        let Some(entity_id) = event.entity else {
            return;
        };
        let Some(entity) = host.entity(entity_id.max(0) as u32) else {
            return;
        };
        let Some(uuid) = entity.uuid(host) else {
            return;
        };
        let was_infected = RUNTIME.lock().unwrap().infected.remove(&uuid).is_some();
        if !was_infected {
            return;
        }
        if let Some(living) = host.living(entity) {
            remove_effect(host, living, "minecraft:hunger");
            remove_effect(host, living, "minecraft:weakness");
            remove_effect(host, living, "minecraft:poison");
            remove_effect(host, living, "minecraft:nausea");
        }
        if let Some(player) = host.player(uuid) {
            let _ = player.tell(host, Text::literal("金苹果清除了丧尸感染。"));
        }
    }

    fn living_death(
        &self,
        host: &mut dyn ServerHost,
        event: &mut LivingDeathEvent<'_>,
    ) -> Flow {
        if !is_zombie_kind(event.kind) {
            return Flow::Continue;
        }
        let Some(entity) = host.entity(event.entity) else {
            return Flow::Continue;
        };
        let Some(pos) = entity.position(host) else {
            return Flow::Continue;
        };
        let Some(level) = entity.level(host) else {
            return Flow::Continue;
        };
        let Some(day) = level.day_time(host).map(day_from_time) else {
            return Flow::Continue;
        };
        if day < 90 {
            return Flow::Continue;
        }
        let chance = if day >= 100 { 35 } else { 15 };
        if rand_u32() % 100 >= chance {
            return Flow::Continue;
        }
        let dimension = level.dimension_id().to_string();
        let players = host.players().server_players();
        let near = players.iter().any(|p| {
            p.dimension(host)
                .map(|d| d.to_string() == dimension)
                .unwrap_or(false)
                && p.entity()
                    .position(host)
                    .map(|pp| {
                        (pp[0] - pos[0]).powi(2)
                            + (pp[1] - pos[1]).powi(2)
                            + (pp[2] - pos[2]).powi(2)
                            <= 16.0 * 16.0
                    })
                    .unwrap_or(false)
        });
        if !near {
            return Flow::Continue;
        }
        let mut nbt = Compound::new();
        nbt.insert("fuse".into(), Tag::Short(12));
        let _ = host.summon(&dimension, "minecraft:tnt", pos, nbt);
        Flow::Continue
    }

    fn server_tick(&self, host: &mut dyn ServerHost, event: &mut ServerTickEvent<'_>) {
        if !matches!(
            event.phase,
            ServerTickPhase::ServerTickEnd { world_running: true }
        ) {
            return;
        }
        let now = SERVER_TICK.fetch_add(1, Ordering::Relaxed) + 1;

        // 每 20 游戏刻（约 1 秒）：状态栏同步、天数播报、月相效果。
        if now % 20 == 0 {
            let players = host.players().server_players();
            if players.is_empty() {
                return;
            }
            let Some((day_time, _level)) = players.iter().find_map(|p| {
                let level = p.level(host)?;
                let time = level.day_time(host)?;
                Some((time, level))
            }) else {
                return;
            };
            let day = day_from_time(day_time);
            let night = is_night_time(day_time);
            let moon = moon_for_day(day);
            let stage = tier_for_day(day);

            let mut announce: Vec<String> = Vec::new();
            {
                let mut rt = RUNTIME.lock().unwrap();
                match rt.last_day {
                    None => rt.last_day = Some(day),
                    Some(old) if old != day => {
                        rt.last_day = Some(day);
                        let old_stage = tier_for_day(old);
                        if stage > old_stage {
                            announce.push(format!(
                                "第 {} 天：丧尸进化到「{}」阶段！",
                                day,
                                stage_name(stage)
                            ));
                        }
                        if let Some(m) = moon {
                            announce.push(format!(
                                "血月预警：今晚将升起{}，{}。",
                                m.name(),
                                m.desc()
                            ));
                        }
                    }
                    _ => {}
                }
            }
            for msg in announce {
                for p in &players {
                    let _ = p.tell(host, Text::literal(msg.clone()));
                }
            }

            let hud = HudState {
                active: true,
                day: day as i32,
                stage: i32::from(stage),
                stage_name: stage_name(stage).to_owned(),
                moon_name: moon.map(|m| m.name().to_owned()).unwrap_or_default(),
                moon_night: night && moon.is_some(),
            };
            let token = HUD_TOKEN.lock().unwrap().clone();
            if let Some(token) = token {
                for p in &players {
                    let _ = token.send(host, *p, &hud);
                }
            }

            if let Some(m) = moon {
                if night {
                    for p in &players {
                        if let Some(living) = host.living(p.entity()) {
                            match m {
                                MoonKind::Green => {
                                    add_effect(host, living, "minecraft:luck", 160, 0, true)
                                }
                                MoonKind::Blue => {
                                    add_effect(host, living, "minecraft:night_vision", 160, 0, true)
                                }
                                _ => {}
                            }
                        }
                    }
                }
            }
        }

        // 每 40 游戏刻：感染症状与到期恢复。
        if now % 40 == 0 {
            let players = host.players().server_players();
            let mut cured: Vec<PlayerRef> = Vec::new();
            let mut active: Vec<PlayerRef> = Vec::new();
            {
                let rt = RUNTIME.lock().unwrap();
                for p in &players {
                    let uuid = p.uuid();
                    if let Some(until) = rt.infected.get(&uuid).copied() {
                        if now >= until {
                            cured.push(*p);
                        } else {
                            active.push(*p);
                        }
                    }
                }
            }
            if !cured.is_empty() {
                let mut rt = RUNTIME.lock().unwrap();
                for p in &cured {
                    rt.infected.remove(&p.uuid());
                }
                drop(rt);
                for p in cured {
                    if let Some(living) = host.living(p.entity()) {
                        remove_effect(host, living, "minecraft:hunger");
                        remove_effect(host, living, "minecraft:weakness");
                    }
                    let _ = p.tell(host, Text::literal("丧尸感染已经消退。"));
                }
            }
            for p in active {
                apply_infection_symptoms(host, p);
            }
        }

        // 每 100 游戏刻：夜间/血月尸潮增援。
        if now % 100 == 0 {
            let players = host.players().server_players();
            for p in players {
                spawn_horde_for_player(host, p, now);
            }
        }
    }

    fn server_stopped(&self, _host: &mut dyn ServerHost, _event: &mut ServerStoppedEvent) {
        SERVER_TICK.store(0, Ordering::Relaxed);
        let mut rt = RUNTIME.lock().unwrap();
        rt.last_day = None;
        rt.zombies.clear();
        rt.infected.clear();
        rt.infect_cd.clear();
        rt.horde_cd.clear();
        *HUD.lock().unwrap() = Some(HudState::inactive());
    }

    fn gui_render_post(&self, host: &dyn ClientHost, event: &mut GuiRenderPostEvent<'_>) {
        if !host.setting_bool("show_hud").unwrap_or(true) {
            return;
        }
        if event.gui_hidden || host.observed_screen_id().is_some() {
            return;
        }
        let state = HUD.lock().unwrap().clone();
        let Some(state) = state else {
            return;
        };
        if !state.active {
            return;
        }
        let [width, _height] = event.batch.size();
        let line1 = format!("第 {} 天 · {}", state.day, state.stage_name);
        let w1 = event.batch.text_width(&line1);
        let x1 = ((width - w1) / 2.0).floor().max(2.0);
        event.batch.text(&line1, [x1, 4.0], 0xFFFF_FFFF, true);
        if !state.moon_name.is_empty() {
            let line2 = if state.moon_night {
                format!("血月之夜 · {}", state.moon_name)
            } else {
                format!("今晚血月 · {}", state.moon_name)
            };
            let w2 = event.batch.text_width(&line2);
            let x2 = ((width - w2) / 2.0).floor().max(2.0);
            event.batch.text(&line2, [x2, 15.0], 0xFFFF_6A6A, true);
        }
    }
}

fn spawn_horde_for_player(host: &mut dyn ServerHost, player: PlayerRef, now: u64) {
    let Some(level) = player.level(host) else {
        return;
    };
    let Some(day_time) = level.day_time(host) else {
        return;
    };
    let day = day_from_time(day_time);
    if day <= 1 {
        return;
    }
    let stage = tier_for_day(day);
    let night = is_night_time(day_time);
    let moon_night = night && moon_for_day(day).is_some();
    if !night && stage < 5 && !moon_night {
        return;
    }
    let uuid = player.uuid();
    let cd = RUNTIME
        .lock()
        .unwrap()
        .horde_cd
        .get(&uuid)
        .copied()
        .unwrap_or(0);
    if now < cd {
        return;
    }
    let Some(pos) = player.entity().position(host) else {
        return;
    };
    let Some(dimension) = player.dimension(host).map(|d| d.to_string()) else {
        return;
    };

    // 统计附近丧尸数量，避免无限堆积。
    let min = [pos[0] - 40.0, pos[1] - 20.0, pos[2] - 40.0];
    let max = [pos[0] + 40.0, pos[1] + 25.0, pos[2] + 40.0];
    let nearby_zombies = level
        .entities_in(host, min, max)
        .map(|list| {
            list.iter()
                .filter(|e| {
                    e.kind(host)
                        .map(|k| is_zombie_kind(&k.id(host)))
                        .unwrap_or(false)
                })
                .count()
        })
        .unwrap_or(0);
    let limit = 8usize + stage as usize * 3 + if moon_night { 6 } else { 0 };
    if nearby_zombies >= limit {
        RUNTIME.lock().unwrap().horde_cd.insert(uuid, now + 80);
        return;
    }

    let count = if moon_night {
        3
    } else if stage >= 2 {
        2
    } else {
        1
    };
    for i in 0..count {
        let angle = (rand_u32() % 360) as f64 * std::f64::consts::PI / 180.0;
        let dist = 10.0 + (rand_u32() % 10) as f64;
        let x = pos[0] + angle.cos() * dist;
        let z = pos[2] + angle.sin() * dist;
        let y = pos[1] + 0.5 + (i as f64 * 0.2);
        let mut nbt = Compound::new();
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        if stage >= 2 && rand_u32() % 2 == 0 {
            nbt.insert("CanPickUpLoot".into(), Tag::Byte(1));
        }
        let _ = host.summon(&dimension, "minecraft:zombie", [x, y, z], nbt);
    }
    let interval = if moon_night { 60 } else if stage >= 2 { 120 } else { 200 };
    RUNTIME
        .lock()
        .unwrap()
        .horde_cd
        .insert(uuid, now.saturating_add(interval));
}