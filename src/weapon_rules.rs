//! Original fictional game equipment. All actual hits use the native arrow
//! physics; these values are game balance, not physical weapon models.
pub const SHOT_DELAY:u64=18;
pub const FAILURE_DELAY:u64=8;
pub const LAUNCHER_DURABILITY:u32=240;
pub const SCOUT_DURABILITY:u32=180;
pub const HEAVY_DURABILITY:u32=320;
pub const AXE_DURABILITY:u32=480;
pub const FIELD_AMMO:&str="zombie_apocalypse:rescue_bolt";
pub const HEAVY_AMMO:&str="zombie_apocalypse:reinforced_bolt";
pub const FIELD_ID:&str="zombie_apocalypse:field_launcher";
pub const SCOUT_ID:&str="zombie_apocalypse:scout_launcher";
pub const HEAVY_ID:&str="zombie_apocalypse:heavy_launcher";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Launcher { Scout, Field, Heavy }
impl Launcher {
    pub const ALL:[Self;3]=[Self::Scout,Self::Field,Self::Heavy];
    pub fn from_id(id:&str)->Option<Self>{
        Self::ALL.into_iter().find(|role|role.id()==id)
    }
    pub const fn id(self)->&'static str{
        match self{Self::Scout=>SCOUT_ID,Self::Field=>FIELD_ID,Self::Heavy=>HEAVY_ID}
    }
    pub const fn ammo(self)->&'static str{
        match self{Self::Heavy=>HEAVY_AMMO,_=>FIELD_AMMO}
    }
    pub const fn durability(self)->u32{
        match self{Self::Scout=>SCOUT_DURABILITY,Self::Field=>LAUNCHER_DURABILITY,Self::Heavy=>HEAVY_DURABILITY}
    }
    pub const fn delay(self)->u64{
        match self{Self::Scout=>12,Self::Field=>SHOT_DELAY,Self::Heavy=>32}
    }
    pub const fn noise(self)->(Band,u64){
        match self{Self::Scout=>(Band::Quiet,35),Self::Field=>(Band::Normal,60),Self::Heavy=>(Band::Heavy,90)}
    }
    pub const fn stats(self)->(f32,f32,f32){
        // Native projectile base damage, game velocity and inaccuracy.
        match self{Self::Scout=>(2.0,1.7,4.0),Self::Field=>(2.7,2.1,3.0),Self::Heavy=>(4.0,2.3,2.5)}
    }
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Band { Quiet,Normal,Heavy }
impl Band{
    const ALL:[Self;3]=[Self::Quiet,Self::Normal,Self::Heavy];
    pub const fn range(self)->f64{
        match self{Self::Quiet=>22.,Self::Normal=>36.,Self::Heavy=>48.}
    }
}
/// Independent expiry per band: a series of quiet shots cannot refresh a
/// previous heavy shot's wider noise radius, or silence it prematurely.
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Noise{until:[u64;3]}
impl Noise{
    pub fn record(&mut self,now:u64,band:Band,ticks:u64){
        let i=band as usize;
        self.until[i]=self.until[i].max(now.saturating_add(ticks));
    }
    pub fn range(self,now:u64)->f64{
        Band::ALL.into_iter().rev().find(|band|{
            let expiry=self.until[*band as usize];expiry>0&&now<=expiry
        }).map(Band::range).unwrap_or(0.)
    }
    pub fn active(self,now:u64)->bool{self.range(now)>0.}
}
pub fn ready(now:u64,next:Option<u64>)->bool{
    next.is_none_or(|until|now>=until)
}
// A missing value consumes the last usable durability point and breaks the tool.
pub fn wear_after_shot(current:u32,max:u32)->Option<u32>{
    let wear=current.saturating_add(1);
    (max>0&&wear<max).then_some(wear)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn rate_limit_is_tick_based_and_non_wrapping(){
        assert!(ready(0,None));
        assert!(!ready(17,Some(SHOT_DELAY)));
        assert!(ready(18,Some(SHOT_DELAY)));
        assert!(ready(u64::MAX,Some(u64::MAX)));
    }
    #[test]fn shot_spends_one_durability_until_the_last_use(){
        for model in Launcher::ALL{
            let cap=model.durability();
            assert_eq!(wear_after_shot(0,cap),Some(1));
            assert_eq!(wear_after_shot(cap-2,cap),Some(cap-1));
            assert_eq!(wear_after_shot(cap-1,cap),None);
        }
        assert_eq!(wear_after_shot(u32::MAX,LAUNCHER_DURABILITY),None);
        assert_eq!(wear_after_shot(0,0),None);
    }
    #[test]fn weapons_are_distinct_and_ids_are_exact(){
        for model in Launcher::ALL{assert_eq!(Launcher::from_id(model.id()),Some(model));}
        assert_eq!(Launcher::from_id("other_mod:field_launcher"),None);
        assert_eq!(Launcher::Scout.ammo(),FIELD_AMMO);
        assert_eq!(Launcher::Field.ammo(),FIELD_AMMO);
        assert_eq!(Launcher::Heavy.ammo(),HEAVY_AMMO);
        assert!(Launcher::Scout.delay()<Launcher::Field.delay());
        assert!(Launcher::Field.delay()<Launcher::Heavy.delay());
        assert!(Launcher::Scout.stats().0<Launcher::Field.stats().0);
        assert!(Launcher::Field.stats().0<Launcher::Heavy.stats().0);
    }
    #[test]fn noise_bands_expire_independently(){
        let mut n=Noise::default();
        assert!(!n.active(0));
        n.record(10,Band::Heavy,90);
        n.record(90,Band::Quiet,35);
        assert_eq!(n.range(99),48.);
        assert_eq!(n.range(101),22.);
        n.record(102,Band::Normal,40);
        assert_eq!(n.range(110),36.);
        assert_eq!(n.range(143),0.);
        assert!(!n.active(143));
    }
    #[test]fn shorter_noise_cannot_cancel_a_longer_shot(){
        let mut n=Noise::default();
        n.record(100,Band::Normal,60);
        n.record(110,Band::Normal,5);
        assert_eq!(n.range(160),36.);
        assert_eq!(n.range(161),0.);
        n.record(u64::MAX-1,Band::Quiet,35);
        assert!(n.active(u64::MAX));
    }
}
