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
}
