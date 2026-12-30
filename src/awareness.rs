//! Bounded, server-authoritative senses and daytime roaming spawns.
//! All state is transient and keyed by player UUID, never by a stale entity handle.
use super::*;
use mod_api::LightLayer;

const MAX_ALERTS: usize = 12;
fn daytime_pressure(stage: i32) -> (u64, usize) {
    match stage {
        1..=2 => (100, 12),
        3..=4 => (80, 20),
        5..=6 => (60, 26),
        _ => (40, 32),
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct Stimulus {
    noise: f64,
    noise_until: u64,
    blood_until: u64,
}
impl Stimulus {
    fn sound(&mut self, radius: f64, now: u64) {
        if self.noise_until <= now {
            self.noise = 0.0;
        }
        self.noise = self.noise.max(radius.clamp(0.0, 36.0));
        self.noise_until = now.saturating_add(20);
    }

    fn audible(self, now: u64) -> f64 {
        if now < self.noise_until { self.noise } else { 0.0 }
    }

    fn blood(self, now: u64) -> f64 {
        if now < self.blood_until { 32.0 } else { 0.0 }
    }
}

pub(super) fn noise(player: PlayerRef, host: &dyn ServerHost, radius: f64) {
    if !survival_target(host, player) || !same_dimension(&player, host, "minecraft:overworld") { return; }
    RUNTIME.lock().unwrap().stimuli.entry(player.uuid()).or_default()
        .sound(radius, SERVER_TICK.load(Ordering::Relaxed));
}

pub(super) fn blood(rt: &mut Runtime, uuid: u128, now: u64) {
    rt.stimuli.entry(uuid).or_default().blood_until = now.saturating_add(200);
}

fn distance2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0]-b[0]).powi(2)+(a[1]-b[1]).powi(2)+(a[2]-b[2]).powi(2)
}

fn box_at(p: [f64;3], radius: f64) -> ([f64;3],[f64;3]) {
    (p.map(|v| v-radius),p.map(|v| v+radius))
}

pub(super) fn tick(host: &mut dyn ServerHost, players: &[PlayerRef], now: u64) {
    if now % 10 != 0 { return; }
    let known: HashSet<_> = players.iter().map(|p| p.uuid()).collect();
    RUNTIME.lock().unwrap().stimuli.retain(|uuid, s|
        known.contains(uuid) && (s.noise_until > now || s.blood_until > now));
    let Some(level) = host.level("minecraft:overworld") else { return };
    let Some(time) = level.day_time(host) else { return };
    if day_from_time(time) < 2 { return; }
    // Each active player supplies at most one bounded perception query per interval.
    for &p in players {
        if !survival_target(host,p) || !same_dimension(&p,host,"minecraft:overworld") { continue; }
        let Some(pos) = p.entity().position(host) else { continue };
        let Some(target) = host.living(p.entity()) else { continue };
        let stimulus = RUNTIME.lock().unwrap().stimuli.get(&p.uuid()).copied().unwrap_or_default();
        let low_health = target.health(host).zip(target.max_health(host))
            .is_some_and(|(hp,max)| hp > 0.0 && max > 0.0 && hp/max <= 0.4);
        let sound = stimulus.audible(now);
        let blood = stimulus.blood(now).max(if low_health { 20.0 } else { 0.0 });
        let lit = level.brightness(host, LightLayer::Block, pos.map(|v| v.floor() as i32))
            .is_some_and(|n| n >= 8);
        let radius = sound.max(blood).max(if lit { 28.0 } else { 0.0 });
        if radius <= 0.0 { continue; }
        let (min,max) = box_at(pos,radius);
        let mut candidates: Vec<_> = level.entities_in(host,min,max).unwrap_or_default()
            .into_iter().filter_map(|e| {
                let at = e.position(host)?;
                let d2 = distance2(at,pos);
                if d2 > radius*radius || !e.is_alive(host).unwrap_or(false) { return None; }
                if !RUNTIME.lock().unwrap().zombie_ids.contains(&e.id()) { return None; }
                Some((d2,e))
            }).collect();
        candidates.sort_by(|a,b| a.0.total_cmp(&b.0));
        for (d2,e) in candidates.into_iter().take(MAX_ALERTS) {
            let Some(mob) = host.mob(e) else { continue };
            // Don't continuously switch an already engaged zombie to another player.
            if mob.target(host).is_some_and(|t| t.entity().is_alive(host).unwrap_or(false)) { continue; }
            let sensed = d2 <= sound*sound || d2 <= blood*blood || (lit && d2 <= 28.0*28.0 &&
                e.eye_position(host).zip(p.entity().eye_position(host)).is_some_and(|(from,to)|
                    level.clip(host,from,to,ClipBlock::Collider,ClipFluid::None).is_some_and(|hit| hit.miss)));
            if sensed { let _ = mob.set_target(host,Some(target)); }
        }
    }

    // Daylight spawning must not rely on the vanilla night-spawn scheduler.
    // The world gets at most one ambient spawn attempt per interval, even with many players.
    let (interval, limit) = daytime_pressure(stage_for_day(day_from_time(time)));
    if now % interval != 0 || is_night(time) ||
        !matches!(level.game_rule(host,"minecraft:spawn_mobs"),Ok(Some(GameRuleValue::Bool(true)))) {
        return;
    }
    let positions: Vec<_> = players.iter().copied().filter(|p|
        survival_target(host,*p) && same_dimension(p,host,"minecraft:overworld"))
        .filter_map(|p| p.entity().position(host)).collect();
    if positions.is_empty() { return; }
    let center = positions[(now / interval) as usize % positions.len()];
    let (min,max) = box_at(center,56.0);
    let Some(nearby) = level.entities_in(host,min,max) else { return };
    let population = nearby.iter().filter(|e| entity_kind(host,**e)
        .is_some_and(|k| is_custom_kind(&k) || is_zombie_kind(&k))).count();
    if population >= limit { return; }
    let Some(at) = horde::ground(host,level,center) else { return };
    if positions.iter().any(|&p| distance2(p,at) < 24.0*24.0) { return; }
    if !level.can_see_sky(host,at.map(|v|v.floor() as i32)).unwrap_or(false) { return; }
    let day = day_from_time(time);
    let kind = match rand_u32()%10 {
        0 if day >= 41 => "zombie_apocalypse:zombie_004",
        1 if day >= 21 => "zombie_apocalypse:zombie_003",
        2 => "zombie_apocalypse:zombie_001",
        3 => "zombie_apocalypse:zombie_002",
        _ => "minecraft:zombie",
    };
    let _ = host.summon("minecraft:overworld",kind,at,Compound::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daytime_pressure_increases_without_exceeding_budget() {
        assert_eq!(daytime_pressure(1),(100,12));
        assert_eq!(daytime_pressure(5),(60,26));
        assert_eq!(daytime_pressure(10),(40,32));
        for n in 2..=10 {
            let (last_interval,last_limit)=daytime_pressure(n-1);
            let (interval,limit)=daytime_pressure(n);
            assert!(interval <= last_interval && limit >= last_limit && limit <= 32);
        }
    }
    #[test]
    fn noise_merges_and_expires() {
        let mut s=Stimulus::default();
        s.sound(30.0,100);
        s.sound(8.0,105);
        assert_eq!(s.audible(124),30.0);
        assert_eq!(s.audible(125),0.0);
        s.sound(200.0,130);
        assert_eq!(s.audible(131),36.0);
        s.sound(8.0,200);
        assert_eq!(s.audible(201),8.0);
    }
    #[test]
    fn blood_expiration_is_per_player() {
        let mut rt=Runtime::new();
        blood(&mut rt,1,100);
        assert_eq!(rt.stimuli[&1].blood(299),32.0);
        assert_eq!(rt.stimuli[&1].blood(300),0.0);
        assert!(!rt.stimuli.contains_key(&2));
    }
}
