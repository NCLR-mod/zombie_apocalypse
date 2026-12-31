//! Original periodic infected patrol encounter. A single world marker is
//! advanced before a spawn or reward, so reloads cannot repeat either action.
const MAGIC: &[u8;8]=b"ZAPAT1\0\0";
const MAX_DAY:i64=1_000_000_000;
pub const FIRST_DAY:i64=8;
pub const PERIOD:i64=7;
pub const PROBES:usize=6;
pub const MAX_ATTEMPTS:u8=12;
pub const TICK_INTERVAL:u64=200;
pub const MIN_RADIUS:f64=24.;
pub const MAX_RADIUS:f64=34.;
pub const ELITE_TAG:&str="za_patrol_elite_v1";

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Record {pub day:i64,pub claimed:bool}

pub fn scheduled(day:i64)->bool {
    (FIRST_DAY..=MAX_DAY).contains(&day) && (day-FIRST_DAY)%PERIOD==0
}
pub fn eligible(day:i64,time:i64,last:Option<Record>,horde:bool)->bool {
    !horde && scheduled(day) && (2000..11000).contains(&time)
        && last.is_none_or(|r|day>r.day)
}
pub fn day_tag(day:i64)->String{format!("za_patrol_day_{day}")}
pub fn can_claim(record:Record,day:i64,tag:&str)->bool{
    !record.claimed && record.day==day && tag==day_tag(day)
}
pub fn bounty(stage:i32)->[(&'static str,u32);3] {
    let tier=stage.clamp(1,10);
    [("zombie_apocalypse:antibiotics",1),
     ("zombie_apocalypse:rescue_bolt",4+(tier as u32-1)/2),
     ("minecraft:bread",3+(tier as u32-1)/3)]
}
fn checksum(data:&[u8])->u64 {
    data.iter().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3))
}
impl Record {
    pub fn encode(self)->Option<Vec<u8>>{
        if !scheduled(self.day){return None}
        let mut data=MAGIC.to_vec();
        data.extend_from_slice(&self.day.to_le_bytes());
        data.push(u8::from(self.claimed));
        data.extend_from_slice(&checksum(&data).to_le_bytes());
        Some(data)
    }
    pub fn decode(data:&[u8])->Option<Self>{
        if data.len()!=25 || &data[..8]!=MAGIC{return None}
        let body=&data[..17];
        if checksum(body)!=u64::from_le_bytes(data[17..].try_into().ok()?){return None}
        let day=i64::from_le_bytes(data[8..16].try_into().ok()?);
        if !scheduled(day)||data[16]>1{return None}
        Some(Self{day,claimed:data[16]==1})
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn patrol_days_and_time_are_bounded(){
        assert!(!scheduled(1));assert!(!scheduled(7));assert!(scheduled(8));
        assert!(scheduled(15));assert!(!scheduled(16));assert!(!scheduled(i64::MAX));
        assert!(eligible(8,2000,None,false));assert!(!eligible(8,1999,None,false));
        assert!(!eligible(8,11000,None,false));assert!(!eligible(8,3000,None,true));
        assert!(MAX_ATTEMPTS<=12 && PROBES<=8 && MIN_RADIUS>=20. && MAX_RADIUS<=40.);
    }
    #[test] fn reservation_prevents_replays_after_clock_changes(){
        let r=Record{day:15,claimed:false};
        assert!(!eligible(8,3000,Some(r),false));
        assert!(!eligible(15,3000,Some(r),false));
        assert!(eligible(22,3000,Some(r),false));
        assert_eq!(Record::decode(&r.encode().unwrap()),Some(r));
    }
    #[test] fn one_native_reward_only_for_current_patrol(){
        let r=Record{day:8,claimed:false};
        assert!(can_claim(r,8,&day_tag(8)));
        assert!(!can_claim(r,9,&day_tag(8)));
        assert!(!can_claim(r,8,&day_tag(15)));
        assert!(!can_claim(Record{claimed:true,..r},8,&day_tag(8)));
    }
    #[test] fn corrupted_record_is_rejected(){
        let mut d=Record{day:8,claimed:true}.encode().unwrap();
        d[8]^=1;assert!(Record::decode(&d).is_none());
        assert!(Record::decode(&d[..20]).is_none());
        assert!(Record{day:7,claimed:false}.encode().is_none());
    }
    #[test] fn rewards_increase_modestly_with_stage(){
        assert_eq!(bounty(1)[0].1,1);assert_eq!(bounty(1)[1].1,4);
        assert_eq!(bounty(10)[1].1,8);assert_eq!(bounty(10)[2].1,6);
        assert_eq!(bounty(-10),bounty(1));assert_eq!(bounty(50),bounty(10));
    }
}
