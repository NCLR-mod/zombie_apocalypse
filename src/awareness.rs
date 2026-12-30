//! Bounded, server-authoritative senses and daytime roaming spawns.
//! All state is transient and keyed by player UUID, never by a stale entity handle.
use super::*;
use mod_api::LightLayer;

const MAX_ALERTS: usize = 12;
fn daytime_pressure(stage: i32) -> (u64, usize) {
    match stage {
        1..=2 => (70, 18),
        3..=4 => (60, 26),
        5..=6 => (40, 34),
        _ => (30, 40),
    }
}

// Extra night pressure is only active on a blood moon, and never stacks with a horde.
fn ambient_pressure(stage: i32, night: bool, blood_moon: bool, horde: bool) -> Option<(u64, usize)> {
    if !night { return Some(daytime_pressure(stage)); }
    if !blood_moon || horde { return None; }
    let (interval, limit) = daytime_pressure(stage);
    Some(((interval.saturating_sub(20)).max(30), (limit + 6).min(40)))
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

    // At most one bounded ambient attempt per interval across all players.
    // Blood moon night pressure is disabled while a dedicated horde is active.
    let day = day_from_time(time);
    let night = is_night(time);
    let blood_moon = night && moon_for_day(level.seed(host).unwrap_or(0),day) == Some(Moon::Blood);
    let horde_active = RUNTIME.lock().unwrap().horde.active;
    let Some((interval, limit)) = ambient_pressure(stage_for_day(day),night,blood_moon,horde_active) else { return };
    if now % interval != 0 ||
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
    let kind = match rand_u32()%10 {
        0 if day >= 41 => "zombie_apocalypse:zombie_004",
        1 if day >= 21 => "zombie_apocalypse:zombie_003",
        2 | 3 | 4 => "zombie_apocalypse:zombie_001",
        5 | 6 => "zombie_apocalypse:zombie_002",
        9 => "minecraft:zombie",
        _ => "zombie_apocalypse:zombie_worms",
    };
    let _ = host.summon("minecraft:overworld",kind,at,Compound::new());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daytime_pressure_increases_without_exceeding_budget() {
        assert_eq!(daytime_pressure(1),(70,18));
        assert_eq!(daytime_pressure(5),(40,34));
        assert_eq!(daytime_pressure(10),(30,40));
        for n in 2..=10 {
            let (last_interval,last_limit)=daytime_pressure(n-1);
            let (interval,limit)=daytime_pressure(n);
            assert!(interval <= last_interval && limit >= last_limit && limit <= 40);
        }
    }
    #[test]
    fn blood_moon_pressure_is_bounded_and_does_not_stack_with_hordes() {
        assert_eq!(ambient_pressure(1,false,false,false), Some((70,18)));
        assert_eq!(ambient_pressure(1,true,false,false), None);
        assert_eq!(ambient_pressure(1,true,true,false), Some((50,24)));
        assert_eq!(ambient_pressure(10,true,true,false), Some((30,40)));
        assert_eq!(ambient_pressure(10,true,true,true), None);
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
