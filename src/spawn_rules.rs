//! Work budgets for original natural-spawn extras and infection outbreaks.
pub const REQUEST_CAP:usize=64;
pub const NATURAL_CAP:usize=96;
pub const OUTBREAK_CAP:usize=100;
pub const REQUEST_BUDGET:usize=4;
pub const EXTRA_BUDGET:usize=6;
pub const REQUEST_LIFETIME:u64=40;
pub const NATURAL_LIFETIME:u64=80;
pub const OUTBREAK_LIFETIME:u64=120;
pub const OUTBREAK_REENTRY_TICKS:u64=200;
pub fn can_issue_outbreak(now:u64,previous:Option<u64>)->bool{
    previous.is_none_or(|tick|now.saturating_sub(tick)>=OUTBREAK_REENTRY_TICKS)
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Kind { Zombie, Infected1, Infected2, Worm }
impl Kind {
    pub const fn id(self)->&'static str {
        match self{
            Self::Zombie=>"minecraft:zombie",
            Self::Infected1=>"zombie_apocalypse:zombie_001",
            Self::Infected2=>"zombie_apocalypse:zombie_002",
            Self::Worm=>"zombie_apocalypse:zombie_worms",
        }
    }
    pub const fn boost_tag(self,strong:bool)->Option<&'static str>{
        if !strong{return None}
        match self{
            Self::Worm=>Some("za_worm_boost_v1"),
            _=>Some("za_outbreak_boost_v1"),
        }
    }
}
/// Interleave the original 10 + 10 + 5 individuals rather than emitting
/// entire groups at once. Queue capacity never alters the normal recipe.
pub fn outbreak_kinds()->[Kind;25]{
    std::array::from_fn(|i|if i<15 {
        [Kind::Infected1,Kind::Infected2,Kind::Worm][i%3]
    }else{
        [Kind::Infected1,Kind::Infected2][(i-15)%2]
    })
}
/// Reserve two normal attempts when both sources are busy; give spare capacity
/// to either source. Bounded attempts include failures, not just successes.
pub fn split(outbreak:usize,natural:usize)->(usize,usize){
    let a=outbreak.min(4);
    let b=natural.min(EXTRA_BUDGET-a);
    (outbreak.min(EXTRA_BUDGET-b),b)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn outbreak_keeps_original_mix(){
        let all=outbreak_kinds();
        assert_eq!(all.iter().filter(|k|**k==Kind::Infected1).count(),10);
        assert_eq!(all.iter().filter(|k|**k==Kind::Infected2).count(),10);
        assert_eq!(all.iter().filter(|k|**k==Kind::Worm).count(),5);
        assert_eq!(&all[..3],&[Kind::Infected1,Kind::Infected2,Kind::Worm]);
    }
    #[test]fn attempts_are_bounded_and_neither_queue_starves(){
        for a in 0..=110{for b in 0..=110{
            let (x,y)=split(a,b);
            assert!(x<=a&&y<=b&&x+y<=EXTRA_BUDGET);
            assert_eq!(x+y,(a+b).min(EXTRA_BUDGET));
            if a>0{assert!(x>0)}if b>0{assert!(y>0)}
        }}
        assert_eq!(split(50,50),(4,2));
        assert_eq!(split(0,50),(0,6));assert_eq!(split(50,0),(6,0));
    }
    #[test]fn expiry_callback_cannot_repeat_a_burst(){
        assert!(can_issue_outbreak(1,None));
        assert!(!can_issue_outbreak(100,Some(100)));
        assert!(!can_issue_outbreak(299,Some(100)));
        assert!(can_issue_outbreak(300,Some(100)));
        assert!(!can_issue_outbreak(99,Some(100)));
    }
    #[test]fn boost_is_native_tag_and_kind_specific(){
        assert_eq!(Kind::Worm.boost_tag(true),Some("za_worm_boost_v1"));
        assert_eq!(Kind::Infected1.boost_tag(true),Some("za_outbreak_boost_v1"));
        assert_eq!(Kind::Zombie.boost_tag(false),None);
        assert!(OUTBREAK_CAP>=25*4 && NATURAL_CAP>=REQUEST_CAP);
    }
}
