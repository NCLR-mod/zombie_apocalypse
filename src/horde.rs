//! One budget per world. Runtime entity IDs are deliberately never written to disk.
use super::*;
use mod_api::{ConfigFileError, ConfigPath, Heightmap};

const OVERWORLD: &str = "minecraft:overworld";
const DURATION: u32 = 6000;
const LIVE_LIMIT: usize = 40;
const BATCH: usize = 2;
const INTERVAL: u64 = 10;
const FILE: &str = "horde-v1.txt";

pub(super) struct Horde {
    pub active: bool,
    pub ids: HashSet<u32>,
    loaded: bool,
    dirty: bool,
    warned: bool,
    next_day: i64,
    ticks: u32,
    remaining: usize,
    cursor: usize,
    resume_grace: u32,
}

impl Horde {
    pub fn new() -> Self {
        Self {
            active: false, ids: HashSet::new(), loaded: false, dirty: false,
            warned: false, next_day: 45, ticks: 0, remaining: 0, cursor: 0, resume_grace: 0,
        }
    }

    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut fields = std::str::from_utf8(bytes).ok()?.split_whitespace();
        let next_day = fields.next()?.parse().ok()?;
        let ticks = fields.next()?.parse().ok()?;
        let remaining = fields.next()?.parse().ok()?;
        if fields.next().is_some() || next_day < 45 || ticks > DURATION
            || remaining > 300 || (ticks == 0 && remaining != 0) { return None; }
        Some(Self { next_day, ticks, remaining, active: ticks > 0, loaded: true, resume_grace: if ticks > 0 { 40 } else { 0 }, ..Self::new() })
    }

    fn encode(&self) -> String {
        format!("{} {} {}\n", self.next_day, self.ticks, self.remaining)
    }

    fn advance(&mut self, day: i64) -> Option<Notice> {
        if !self.active {
            if day >= self.next_day {
                self.active = true;
                self.warned = false;
                self.next_day = day + i64::from(rand_range(8,12));
                self.ticks = DURATION;
                self.remaining = rand_range(150,300) as usize;
                self.ids.clear();
                self.dirty = true;
                return Some(Notice::HordeStart);
            }
            if !self.warned && day == self.next_day - 1 {
                self.warned = true;
                return Some(Notice::HordeWarn);
            }
            return None;
        }
        self.ticks = self.ticks.saturating_sub(1);
        self.resume_grace = self.resume_grace.saturating_sub(1);
        // Missed spawn positions do not count as kills. Allow loaded mobs time to rejoin.
        let expired = self.ticks == 0;
        if expired || (self.resume_grace == 0 && self.remaining == 0 && self.ids.is_empty()) {
            self.active = false;
            self.ticks = 0;
            self.remaining = 0;
            self.ids.clear();
            self.dirty = true;
            return Some(if expired { Notice::HordeExpired } else { Notice::HordeRetreat });
        }
        if self.ticks % 100 == 0 { self.dirty = true; }
        (self.ticks % 200 == 0).then_some(Notice::HordeStatus(self.remaining + self.ids.len()))
    }

    fn budget(&self) -> usize {
        if !self.active || self.resume_grace > 0 { return 0; }
        BATCH.min(self.remaining).min(LIVE_LIMIT.saturating_sub(self.ids.len()))
    }

    pub fn tag(&self) -> Option<String> {
        self.active.then(|| format!("za_wave_{}", self.next_day))
    }
}

pub(super) fn track_returning(host: &dyn ServerHost, e: EntityRef) {
    let tag = RUNTIME.lock().unwrap().horde.tag();
    if let Some(tag) = tag {
        if e.tags(host).is_some_and(|tags| tags.contains(&tag)) {
            RUNTIME.lock().unwrap().horde.ids.insert(e.id());
        }
    }
}

pub(super) fn initialize(host: &dyn ServerHost) {
    if RUNTIME.lock().unwrap().horde.loaded { return; }
    if load(host) && RUNTIME.lock().unwrap().horde.active {
        let seen: Vec<_> = RUNTIME.lock().unwrap().zombie_ids.iter().copied().collect();
        for id in seen {
            if let Some(e) = host.entity(id) { track_returning(host,e); }
        }
    }
}

fn load(host: &dyn ServerHost) -> bool {
    if RUNTIME.lock().unwrap().horde.loaded { return true; }
    let Ok(path) = ConfigPath::new(FILE) else { return false };
    let state = match host.world_data_files().read(&path) {
        Ok(bytes) => Horde::decode(&bytes),
        Err(ConfigFileError::NotFound) => Some(Horde { loaded: true, ..Horde::new() }),
        Err(_) => None,
    };
    // Do not overwrite an unreadable file or repeat a wave on a failed read.
    let Some(state) = state else { return false };
    RUNTIME.lock().unwrap().horde = state;
    true
}

pub(super) fn save_current(host: &dyn ServerHost) {
    let data = {
        let rt = RUNTIME.lock().unwrap();
        if !rt.horde.loaded { return; }
        rt.horde.encode()
    };
    let Ok(path) = ConfigPath::new(FILE) else { return };
    let failed = host.world_data_files().write(&path, data.as_bytes()).is_err();
    RUNTIME.lock().unwrap().horde.dirty = failed;
}

pub(super) fn ground(host: &dyn ServerHost, level: LevelRef, center: [f64;3]) -> Option<[f64;3]> {
    let angle = rand_f64() * std::f64::consts::TAU;
    let radius = 24.0 + 20.0 * rand_f64();
    let x = (center[0] + angle.cos()*radius).floor() as i32;
    let z = (center[2] + angle.sin()*radius).floor() as i32;
    if !level.is_loaded(host,[x,center[1] as i32,z]) { return None; }
    let chunk = level.chunk_ref(host,[x >> 4,z >> 4])?;
    let heights = chunk.heightmap(host,Heightmap::MotionBlockingNoLeaves)?;
    let y = i32::from(*heights.get(((x & 15) + (z & 15)*16) as usize)?);
    if (y as f64 - center[1]).abs() > 20.0 || !block_collides(host,level,[x,y-1,z]) {
        return None;
    }
    for dy in 0..2 {
        if !matches!(block_id(host, level, [x, y+dy, z])?.as_str(), "minecraft:air" | "minecraft:cave_air") {
            return None;
        }
    }
    Some([x as f64+0.5, y as f64, z as f64+0.5])
}

pub(super) fn tick(host: &mut dyn ServerHost, players: &[PlayerRef], now: u64) {
    if now % INTERVAL != 0 && !RUNTIME.lock().unwrap().horde.active { return; }
    let Some(level) = host.level(OVERWORLD) else { return };
    if !matches!(level.game_rule(host,"minecraft:spawn_mobs"),Ok(Some(GameRuleValue::Bool(true)))) { return; }
    let Some(day) = level.day_time(host).map(day_from_time) else { return };
    if day < 40 { return; }
    if !RUNTIME.lock().unwrap().horde.loaded { return; }
    let targets: Vec<_> = players.iter().copied()
        .filter(|p| same_dimension(p,host,OVERWORLD) && survival_target(host,*p)).collect();
    if targets.is_empty() { return; }
    let (notice, dirty, budget, offset, tag) = {
        let mut rt = RUNTIME.lock().unwrap();
        let h = &mut rt.horde;
        let notice = h.advance(day);
        let budget = if now % INTERVAL == 0 { h.budget() } else { 0 };
        let offset = h.cursor;
        h.cursor = (offset + budget) % targets.len();
        (notice, h.dirty, budget, offset, if budget > 0 { h.tag() } else { None })
    };
    if dirty && (notice.is_some() || now % 100 == 0) { save_current(host); }
    if let Some(n) = notice {
        for p in players {
            let msg = Text::literal(notice_text(n, &player_lang(p.uuid())));
            if matches!(n,Notice::HordeStatus(_)) { let _ = p.action_bar(host,msg); }
            else { let _ = p.tell(host,msg); }
        }
    }
    let Some(tag) = tag else { return };
    for i in 0..budget {
        let p = targets[(offset+i)%targets.len()];
        let Some(pp) = p.entity().position(host) else { continue };
        let Some(at) = ground(host,level,pp) else { continue };
        if targets.iter().any(|other| other.entity().position(host).is_some_and(|pos|
            (pos[0]-at[0]).powi(2)+(pos[2]-at[2]).powi(2) < 16.0*16.0)) { continue; }
        let Some(id) = host.summon(OVERWORLD,pick_horde_kind(),at,Compound::new()) else { continue };
        let Some(e) = host.entity(id) else { continue };
        let _ = e.add_tag(host,&tag);
        if let (Some(mob),Some(t)) = (host.mob(e),host.living(p.entity())) {
            let _ = mob.set_target(host,Some(t));
        }
        let mut rt = RUNTIME.lock().unwrap();
        rt.horde.ids.insert(id);
        rt.horde.remaining = rt.horde.remaining.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejoin_resumes_budget_without_reusing_entity_ids() {
        let mut h = Horde::new();
        assert!(matches!(h.advance(44),Some(Notice::HordeWarn)));
        assert!(matches!(h.advance(45),Some(Notice::HordeStart)));
        h.remaining -= 2;
        h.ids.insert(12);
        let mut saved = Horde::decode(h.encode().as_bytes()).unwrap();
        assert!(saved.ids.is_empty());
        assert_eq!(saved.remaining,h.remaining);
        assert_eq!(saved.budget(),0);
        assert_eq!(saved.next_day,h.next_day);
        assert!(saved.advance(45).is_none());
        assert_eq!(saved.ticks,5999);
        saved.ticks = 1;
        assert!(matches!(saved.advance(45),Some(Notice::HordeExpired)));
        assert!(Horde::decode(saved.encode().as_bytes()).unwrap().advance(45).is_none());
    }
    #[test]
    fn cap_is_global_and_failed_attempts_do_not_end_wave() {
        let mut h = Horde::new();
        h.advance(45);
        assert_eq!(h.budget(),2);
        for _ in 0..80 { h.advance(45); }
        assert!(h.active);
        h.ids.extend(0..39);
        assert_eq!(h.budget(),1);
        h.ids.insert(39);
        assert_eq!(h.budget(),0);
        for bad in ["0 0 0","46 9999 3","46 0 1","45 12 800","bad"] {
            assert!(Horde::decode(bad.as_bytes()).is_none());
        }
    }
}
