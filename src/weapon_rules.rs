//! Pure balance rules for the original emergency launcher.
pub const SHOT_DELAY: u64 = 18;
pub const FAILURE_DELAY: u64 = 8;
pub const LOUD_TICKS: u64 = 60;
pub const LOUD_RANGE: f64 = 36.;
pub const LAUNCHER_DURABILITY: u32 = 240;

pub fn ready(now: u64, next: Option<u64>) -> bool {
    next.is_none_or(|until| now>=until)
}

// A missing value consumes the last usable durability point and breaks the tool.
pub fn wear_after_shot(current: u32, max: u32) -> Option<u32> {
    let wear=current.saturating_add(1);
    (max>0 && wear<max).then_some(wear)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rate_limit_is_tick_based_and_non_wrapping() {
        assert!(ready(0,None));
        assert!(!ready(17,Some(SHOT_DELAY)));
        assert!(ready(18,Some(SHOT_DELAY)));
        assert!(ready(u64::MAX,Some(u64::MAX)));
    }
    #[test]
    fn shot_spends_one_durability_until_the_last_use() {
        assert_eq!(wear_after_shot(0,LAUNCHER_DURABILITY),Some(1));
        assert_eq!(wear_after_shot(238,LAUNCHER_DURABILITY),Some(239));
        assert_eq!(wear_after_shot(239,LAUNCHER_DURABILITY),None);
        assert_eq!(wear_after_shot(u32::MAX,LAUNCHER_DURABILITY),None);
        assert_eq!(wear_after_shot(0,0),None);
    }
}
