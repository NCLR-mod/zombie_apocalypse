//! Original first-aid and readable infection progression, independent of the SDK.
pub const DRESSING_REDUCTION:u32=2;
pub const MAX_PARTIAL:u32=4;
pub const SYMPTOM_TICKS:i32=40;
pub const WEAKNESS_AT:i32=1200;
pub const SLOWNESS_AT:i32=600;
pub const PULSE_INTERVAL:u64=100;

pub fn treat_partial(hits:u32,active:bool,pending:bool)->Option<u32>{
    (!active&&!pending&&(1..=MAX_PARTIAL).contains(&hits))
        .then(||hits.saturating_sub(DRESSING_REDUCTION))
}
/// Keep the existing i32 HUD wire field: positive is time, negative is
/// partial exposure. The original client ignores the latter.
pub fn hud_value(seconds:i32,hits:u32,pending:bool)->i32 {
    if seconds>0{return seconds}
    if pending{return 180}
    -(hits.min(MAX_PARTIAL) as i32)
}
pub fn weakness(remaining:i32)->bool{(1..=WEAKNESS_AT).contains(&remaining)}
pub fn slowness(remaining:i32)->bool{(1..=SLOWNESS_AT).contains(&remaining)}
pub fn pulse(remaining:i32,health:f32,now:u64)->f32{
    // Symptoms cannot directly kill a player before the visible countdown.
    // Other enemies, fire or the outbreak itself still can.
    if !slowness(remaining)||now%PULSE_INTERVAL!=0||!health.is_finite(){return 0.}
    (health-1.).clamp(0.,2.)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn dressing_only_treats_partial_exposure(){
        assert_eq!(treat_partial(1,false,false),Some(0));
        assert_eq!(treat_partial(4,false,false),Some(2));
        assert_eq!(treat_partial(2,false,false),Some(0));
        assert_eq!(treat_partial(0,false,false),None);
        assert_eq!(treat_partial(4,true,false),None);
        assert_eq!(treat_partial(4,false,true),None);
        assert_eq!(treat_partial(5,false,false),None);
    }
    #[test]fn hud_preserves_countdown_protocol(){
        assert_eq!(hud_value(27,4,false),27);assert_eq!(hud_value(0,0,false),0);
        assert_eq!(hud_value(0,3,false),-3);assert_eq!(hud_value(0,99,false),-4);
        assert_eq!(hud_value(0,0,true),180);
    }
    #[test]fn symptoms_are_stage_bound(){
        assert!(!weakness(1201));assert!(weakness(1200));
        assert!(!slowness(601));assert!(slowness(600));assert!(!slowness(0));
    }
    #[test]fn pulse_does_not_kill_or_repeat_each_tick(){
        assert_eq!(pulse(600,20.,100),2.);assert_eq!(pulse(600,2.,100),1.);
        assert_eq!(pulse(600,1.,100),0.);assert_eq!(pulse(600,20.,101),0.);
        assert_eq!(pulse(601,20.,100),0.);assert_eq!(pulse(600,f32::NAN,100),0.);
    }
}
