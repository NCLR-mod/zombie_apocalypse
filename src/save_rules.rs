//! Versioned, bounded world-event checkpoint. Does not persist ephemeral entity IDs.
const MAGIC:&[u8;8]=b"ZAEVT1\0\0";
const MAX_RECORDS:usize=2048;
const MAX_DAY:i64=1_000_000_000;
pub const RESERVATION_BATCH:i32=24;
pub const HORDE_DURATION:i64=6000;
pub const INFECTION_PENDING:u8=5;

#[derive(Clone,Debug,PartialEq,Eq)]
pub struct SaveState {
    pub last_day:i64,
    pub last_warn:i64,
    pub last_moon:i64,
    pub last_horde_warn:i64,
    pub next_day:i64,
    pub active:bool,
    pub warned:bool,
    pub timer:i64,
    pub event_id:u64,
    pub target:i32,
    pub pending:i32,
    pub issued:i32,
    /// 1..4 partial hits; 5 means pending native infection application.
    pub infection:Vec<(u128,u8)>,
}
impl Default for SaveState {
    fn default()->Self{
        Self{last_day:0,last_warn:0,last_moon:0,last_horde_warn:0,next_day:45,
            active:false,warned:false,timer:0,event_id:0,target:0,pending:0,issued:0,infection:Vec::new()}
    }
}
pub fn issue_cap(target:i32)->i32 { target.clamp(0,300)*3 }
pub fn reserve(pending:i32,issued:i32,target:i32)->i32 {
    pending.clamp(0,RESERVATION_BATCH).min(issue_cap(target).saturating_sub(issued).max(0))
}
pub fn saved_budget(pending:i32,reserved:i32,issued:i32,clean:bool)->(i32,i32){
    // Crash snapshots charge the reserved batch before any world spawn happens.
    // A clean stop can give back the unused part of the reservation.
    let n=if clean {0} else {reserved.clamp(0,pending.max(0))};
    ((pending-n).max(0),issued.saturating_add(n))
}
fn checksum(data:&[u8])->u64 {
    data.iter().fold(0xcbf29ce484222325u64,|h,b|(h^u64::from(*b)).wrapping_mul(0x100000001b3))
}
impl SaveState {
    fn valid(&self)->bool {
        [self.last_day,self.last_warn,self.last_moon,self.last_horde_warn].into_iter().all(|n|(0..=MAX_DAY).contains(&n)) &&
        (1..=MAX_DAY).contains(&self.next_day) &&
        if self.active {
            self.event_id!=0 && (1..=HORDE_DURATION).contains(&self.timer) &&
            (150..=300).contains(&self.target) && (0..=self.target).contains(&self.pending) &&
            (0..=issue_cap(self.target)).contains(&self.issued) &&
            self.issued.saturating_add(self.pending)<=issue_cap(self.target)
        } else { self.timer==0 && self.event_id==0 && self.target==0 && self.pending==0 && self.issued==0 }
    }
    pub fn encode(&self)->Option<Vec<u8>> {
        if !self.valid(){return None}
        let mut records=self.infection.clone();
        records.retain(|(_,hits)|(1..=INFECTION_PENDING).contains(hits));
        // Pending infections have priority if an unusually large server exceeds the bound.
        records.sort_unstable_by(|a,b|b.1.cmp(&a.1).then_with(||a.0.cmp(&b.0)));
        let mut seen=std::collections::HashSet::new();
        records.retain(|(u,_)|seen.insert(*u));
        records.truncate(MAX_RECORDS);
        records.sort_unstable_by_key(|(u,_)|*u);
        let mut out=MAGIC.to_vec();
        for v in [self.last_day,self.last_warn,self.last_moon,self.last_horde_warn,self.next_day,self.timer] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.extend_from_slice(&self.event_id.to_le_bytes());
        out.push(u8::from(self.active));
        out.push(u8::from(self.warned));
        for v in [self.target,self.pending,self.issued]{out.extend_from_slice(&v.to_le_bytes());}
        out.extend_from_slice(&(records.len() as u16).to_le_bytes());
        for (uuid,hits) in records {
            out.extend_from_slice(&uuid.to_le_bytes());
            out.push(hits);
        }
        let crc=checksum(&out);
        out.extend_from_slice(&crc.to_le_bytes());
        Some(out)
    }
    pub fn decode(data:&[u8])->Option<Self> {
        if data.len()<88 || data.len()>88+MAX_RECORDS*17 || data.get(..8)?!=MAGIC.as_slice(){return None}
        let (body,hash)=data.split_at(data.len().checked_sub(8)?);
        if checksum(body)!=u64::from_le_bytes(hash.try_into().ok()?){return None}
        let mut cursor=8;
        fn take<const N:usize>(data:&[u8],cursor:&mut usize)->Option<[u8;N]>{
            let end=(*cursor).checked_add(N)?;
            let bytes=data.get(*cursor..end)?.try_into().ok()?;
            *cursor=end;
            Some(bytes)
        }
        let last_day=i64::from_le_bytes(take(body,&mut cursor)?);
        let last_warn=i64::from_le_bytes(take(body,&mut cursor)?);
        let last_moon=i64::from_le_bytes(take(body,&mut cursor)?);
        let last_horde_warn=i64::from_le_bytes(take(body,&mut cursor)?);
        let next_day=i64::from_le_bytes(take(body,&mut cursor)?);
        let timer=i64::from_le_bytes(take(body,&mut cursor)?);
        let event_id=u64::from_le_bytes(take(body,&mut cursor)?);
        let [active]=take::<1>(body,&mut cursor)?;
        let [warned]=take::<1>(body,&mut cursor)?;
        if active>1 || warned>1 {return None}
        let target=i32::from_le_bytes(take(body,&mut cursor)?);
        let pending=i32::from_le_bytes(take(body,&mut cursor)?);
        let issued=i32::from_le_bytes(take(body,&mut cursor)?);
        let count=u16::from_le_bytes(take(body,&mut cursor)?) as usize;
        if count>MAX_RECORDS || body.len()!=cursor+count*17{return None}
        let mut infection=Vec::with_capacity(count);
        for _ in 0..count {
            let uuid=u128::from_le_bytes(take(body,&mut cursor)?);
            let [hits]=take::<1>(body,&mut cursor)?;
            if !(1..=INFECTION_PENDING).contains(&hits) || infection.last().is_some_and(|(last,_)|*last>=uuid){return None}
            infection.push((uuid,hits));
        }
        let s=Self{last_day,last_warn,last_moon,last_horde_warn,next_day,
            active:active!=0,warned:warned!=0,timer,event_id,target,pending,issued,infection};
        s.valid().then_some(s)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn default_roundtrip(){
        let s=SaveState::default();
        let data=s.encode().unwrap();
        assert_eq!(data.len(),88);
        assert_eq!(SaveState::decode(&data),Some(s));
    }
    #[test]
    fn active_roundtrip_and_pending_infection(){
        let s=SaveState{active:true,timer:1234,event_id:77,target:200,pending:80,issued:40,
            next_day:53,last_day:45,infection:vec![(7,4),(9,5)],..SaveState::default()};
        assert_eq!(SaveState::decode(&s.encode().unwrap()),Some(s.clone()));
        let mut bytes=s.encode().unwrap();bytes[35]^=3;
        assert_eq!(SaveState::decode(&bytes),None);
        let mut bad=s;bad.pending=500;
        assert!(bad.encode().is_none());
    }
    #[test]
    fn reserved_credits_survive_crash_without_reissuing(){
        let batch=reserve(150,0,150);assert_eq!(batch,24);
        assert_eq!(saved_budget(150,batch,0,false),(126,24));
        // Five actual spawns: remaining/reserved both decrease, so on-disk credit stays equal.
        assert_eq!(saved_budget(145,batch-5,5,false),(126,24));
        assert_eq!(saved_budget(145,batch-5,5,true),(145,5));
        assert_eq!(reserve(20,449,150),1);
        assert_eq!(reserve(20,450,150),0);
    }
    #[test]
    fn records_are_sorted_and_bounded(){
        let mut s=SaveState::default();
        s.infection=(0..3000).rev().map(|i|(i,if i==2999{5}else{1})).collect();
        let loaded=SaveState::decode(&s.encode().unwrap()).unwrap();
        assert_eq!(loaded.infection.len(),MAX_RECORDS);
        assert!(loaded.infection.contains(&(2999,5)));
        assert!(loaded.infection.windows(2).all(|r|r[0].0<r[1].0));
    }
}
