//! Pure gameplay rules, kept separate from Horizon's host interface.

pub(crate) const INFECTION_HITS: u32 = 5;
pub(crate) const INFECTION_TICKS: i32 = 3600;
pub(crate) const HORDE_TICKS: i64 = 6000;
pub(crate) const HORDE_SPAWN_BUDGET: i32 = 6;

pub(crate) fn short_kind(kind: &str) -> &str {
    kind.strip_prefix("minecraft:")
        .or_else(|| kind.strip_prefix("zombie_apocalypse:"))
        .unwrap_or(kind)
}

pub(crate) fn first_spawn_day(kind: &str) -> Option<i64> {
    match kind {
        "minecraft:zombie"
        | "zombie_apocalypse:zombie_001"
        | "zombie_apocalypse:zombie_002"
        | "zombie_apocalypse:zombie_003"
        | "zombie_apocalypse:zombie_004"
        | "zombie_apocalypse:zombie_worms" => Some(2),
        _ => None,
    }
}

pub(crate) fn clone_rolls(stage: i32) -> i32 {
    if stage >= 10 { 4 } else if stage >= 5 { 2 } else { 1 }
}

pub(crate) fn can_place_blocks(stage: i32) -> bool {
    stage >= 6
}

pub(crate) fn scaled_health(current: f32, previous: f32, next: f32) -> f32 {
    if previous > 0.0 {
        (current / previous).clamp(0.0, 1.0) * next
    } else {
        current.clamp(0.0, next)
    }
}

pub(crate) fn horde_expired(ticks: i64) -> bool {
    ticks <= 0
}

// Independent, deliberately modest equipment progression and combat timing.
use std::collections::{HashSet, VecDeque};

pub(crate) const AI_SCAN_INTERVAL: u64 = 5;
pub(crate) const AI_BUDGET: usize = 48;
pub(crate) const AI_QUEUE_CAP: usize = 1024;
pub(crate) const NAV_BUDGET: usize = 8;
pub(crate) const SHOT_BUDGET: usize = 4;

pub(crate) fn refresh_pending(queue: &mut VecDeque<u32>, seen: &HashSet<u32>, order: impl IntoIterator<Item=u32>, cap: usize) {
    queue.retain(|id| seen.contains(id));
    let mut queued: HashSet<u32> = queue.iter().copied().collect();
    for id in order {
        if queue.len() >= cap { break; }
        if seen.contains(&id) && queued.insert(id) { queue.push_back(id); }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kit { None, Sword, Miner, Shield, Bow, Crossbow }

pub(crate) fn kit_for(stage: i32, roll: u32) -> Kit {
    let r = roll % 100;
    if stage >= 7 && r < 5 { Kit::Crossbow }
    else if stage >= 6 && (5..12).contains(&r) { Kit::Bow }
    else if stage >= 5 && (12..20).contains(&r) { Kit::Shield }
    else if stage >= 4 && (20..30).contains(&r) { Kit::Miner }
    else if stage >= 3 && (30..42).contains(&r) { Kit::Sword }
    else { Kit::None }
}

pub(crate) fn follow_range(stage: i32) -> f64 {
    match stage { 1 => 18., 2 => 22., 3..=4 => 24., 5..=6 => 28., 7..=9 => 32., _ => 36. }
}

pub(crate) fn breach_wait(stage: i32) -> u64 {
    if stage >= 7 { 15 } else { 35 }
}

pub(crate) fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0]-b[0]).powi(2) + (a[1]-b[1]).powi(2) + (a[2]-b[2]).powi(2)
}

pub(crate) fn horizontal_dir(from: [f64; 3], to: [f64; 3]) -> Option<[f64; 2]> {
    let dx = to[0]-from[0];
    let dz = to[2]-from[2];
    let len = dx.hypot(dz);
    (len.is_finite() && len > 0.15).then(|| [dx/len, dz/len])
}

pub(crate) fn frontal(pos: [f64; 3], view: [f64; 3], source: Option<[f64; 3]>) -> bool {
    let Some(source) = source else { return false };
    let Some(dir) = horizontal_dir(pos, source) else { return false };
    let len = view[0].hypot(view[2]);
    len.is_finite() && len > 0.001 && (dir[0]*view[0] + dir[1]*view[2])/len >= 0.35
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShotClock { pub(crate) drawn_until: Option<u64>, pub(crate) ready_at: u64 }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShotAction { Wait, Draw, Fire }

impl ShotClock {
    pub(crate) fn step(&mut self, now: u64, target_ok: bool, crossbow: bool) -> ShotAction {
        if !target_ok { self.drawn_until = None; return ShotAction::Wait; }
        if let Some(end) = self.drawn_until {
            return if now >= end { ShotAction::Fire } else { ShotAction::Wait };
        }
        if now < self.ready_at { return ShotAction::Wait; }
        self.drawn_until = Some(now.saturating_add(if crossbow { 32 } else { 24 }));
        ShotAction::Draw
    }
    pub(crate) fn fired(&mut self, now: u64, crossbow: bool, success: bool) {
        self.drawn_until = None;
        self.ready_at = now.saturating_add(if !success { 12 } else if crossbow { 48 } else { 35 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_namespaces_only() {
        assert_eq!(short_kind("minecraft:zombie"), "zombie");
        assert_eq!(short_kind("zombie_apocalypse:zombie_001"), "zombie_001");
        assert_eq!(short_kind("other_mod:zombie_001"), "other_mod:zombie_001");
    }

    #[test]
    fn all_declared_custom_zombies_can_spawn_after_day_one() {
        for kind in ["zombie_001", "zombie_002", "zombie_003", "zombie_004", "zombie_worms"] {
            assert_eq!(first_spawn_day(&format!("zombie_apocalypse:{kind}")), Some(2));
        }
        assert_eq!(first_spawn_day("minecraft:zombie"), Some(2));
        assert_eq!(first_spawn_day("other_mod:zombie_001"), None);
    }

    #[test]
    fn progression_boundaries() {
        assert_eq!(clone_rolls(4), 1);
        assert_eq!(clone_rolls(5), 2);
        assert_eq!(clone_rolls(9), 2);
        assert_eq!(clone_rolls(10), 4);
        assert!(!can_place_blocks(5));
        assert!(can_place_blocks(6));
    }

    #[test]
    fn changing_moon_or_stage_does_not_heal_damage() {
        assert_eq!(scaled_health(10.0, 20.0, 40.0), 20.0);
        assert_eq!(scaled_health(20.0, 40.0, 20.0), 10.0);
        assert_eq!(scaled_health(0.0, 20.0, 40.0), 0.0);
    }

    #[test]
    fn horde_ends_by_time_not_loaded_entity_count() {
        assert!(!horde_expired(1));
        assert!(horde_expired(0));
        assert!(horde_expired(-1));
        assert_eq!(HORDE_TICKS / 20, 300);
        assert!(HORDE_SPAWN_BUDGET > 0 && HORDE_SPAWN_BUDGET <= 8);
    }

    #[test]
    fn gradual_equipment_unlocks_and_never_equips_every_zombie() {
        for r in 0..100 {
            assert_eq!(kit_for(2, r), Kit::None);
            assert!(!matches!(kit_for(4, r), Kit::Bow | Kit::Crossbow | Kit::Shield));
            assert_ne!(kit_for(6, r), Kit::Crossbow);
        }
        assert_eq!(kit_for(7, 0), Kit::Crossbow);
        assert_eq!(kit_for(7, 90), Kit::None);
        assert_eq!(follow_range(1), 18.);
        assert_eq!(follow_range(10), 36.);
        assert!(breach_wait(7) < breach_wait(4));
    }
    #[test]
    fn bow_has_draw_and_cooldown_and_cancels_if_target_lost() {
        let mut c = ShotClock::default();
        assert_eq!(c.step(1, true, false), ShotAction::Draw);
        assert_eq!(c.step(24, true, false), ShotAction::Wait);
        assert_eq!(c.step(25, false, false), ShotAction::Wait);
        assert_eq!(c.step(26, true, false), ShotAction::Draw);
        assert_eq!(c.step(50, true, false), ShotAction::Fire);
        c.fired(50, false, true);
        assert_eq!(c.step(84, true, false), ShotAction::Wait);
        assert_eq!(c.step(85, true, false), ShotAction::Draw);
    }
    #[test]
    fn crossbow_budget_can_hold_ready_without_duplicate_shots() {
        let mut c = ShotClock::default();
        assert_eq!(c.step(10, true, true), ShotAction::Draw);
        assert_eq!(c.step(41, true, true), ShotAction::Wait);
        assert_eq!(c.step(42, true, true), ShotAction::Fire);
        assert_eq!(c.step(45, true, true), ShotAction::Fire);
        c.fired(45, true, true);
        assert_eq!(c.step(46, true, true), ShotAction::Wait);
        assert_eq!(c.step(93, true, true), ShotAction::Draw);
    }
    #[test]
    fn shield_only_protects_from_front_and_known_source() {
        let p = [0., 0., 0.];
        let view = [0., 0., 1.];
        assert!(frontal(p, view, Some([0., 0., 3.])));
        assert!(!frontal(p, view, Some([0., 0., -3.])));
        assert!(!frontal(p, view, Some([3., 0., 0.])));
        assert!(!frontal(p, view, None));
    }
    #[test]
    fn direction_and_work_budgets_are_bounded() {
        assert_eq!(horizontal_dir([0.,0.,0.], [4.,2.,0.]), Some([1.,0.]));
        assert_eq!(horizontal_dir([0.,0.,0.], [0.,2.,0.]), None);
        assert!(AI_BUDGET <= 64 && AI_QUEUE_CAP >= AI_BUDGET);
        assert!(NAV_BUDGET <= AI_BUDGET && SHOT_BUDGET <= AI_BUDGET);
        assert_eq!(AI_SCAN_INTERVAL, 5);
    }

    #[test]
    fn queue_preserves_fair_order_and_removes_stale_ids() {
        let seen: HashSet<u32> = [2,3,4,5,6].into_iter().collect();
        let mut queue: VecDeque<u32> = [1,2,3].into_iter().collect();
        refresh_pending(&mut queue,&seen,[4,2,5,6],4);
        assert_eq!(queue.iter().copied().collect::<Vec<_>>(),vec![2,3,4,5]);
        queue.drain(..2);
        refresh_pending(&mut queue,&seen,[2,3,4,5,6],4);
        assert_eq!(queue.into_iter().collect::<Vec<_>>(),vec![4,5,2,3]);
    }
}
