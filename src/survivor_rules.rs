//! Survivor camp one-shot roles and supply prices.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Role { Guard, Medic, Supplier }
impl Role {
    pub const ALL:[Self;3]=[Self::Guard,Self::Medic,Self::Supplier];
    pub const fn bit(self)->u8 {
        match self { Self::Guard=>1,Self::Medic=>2,Self::Supplier=>4 }
    }
    pub const fn tag(self)->&'static str {
        match self {
            Self::Guard=>"za_survivor_guard_v1",
            Self::Medic=>"za_survivor_medic_v1",
            Self::Supplier=>"za_survivor_supplier_v1",
        }
    }
    pub const fn purchase(self)->Option<(&'static str,u32,u32)> {
        match self {
            Self::Guard=>None,
            Self::Medic=>Some(("zombie_apocalypse:antibiotics",6,1)),
            Self::Supplier=>Some(("zombie_apocalypse:rescue_bolt",3,4)),
        }
    }
}
pub const COMPLETE:u8=7;
pub fn decode(bytes:&[u8])->Option<u8> {
    // Unknown versions/corruption are fail-closed, never treated as empty.
    if bytes.len()==2 && bytes[0]==1 && bytes[1]&!COMPLETE==0 {
        Some(bytes[1])
    } else { None }
}
pub fn encode(mask:u8)->[u8;2] { [1,mask&COMPLETE] }
pub fn next_role(mask:u8)->Option<Role> {
    Role::ALL.into_iter().find(|r|mask&r.bit()==0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roles_are_reserved_once() {
        let mut mask=0;
        for r in Role::ALL {
            assert_eq!(next_role(mask),Some(r));
            mask|=r.bit();
            assert_eq!(decode(&encode(mask)),Some(mask));
        }
        assert_eq!(mask,COMPLETE);
        assert_eq!(next_role(mask),None);
    }
    #[test]
    fn corrupt_marker_does_not_allow_duplicate_camps() {
        for bad in [&[][..],&[1][..],&[2,0][..],&[1,8][..],&[1,7,0][..]] {
            assert_eq!(decode(bad),None);
        }
    }
    #[test]
    fn guard_does_not_sell_and_supplies_have_cost() {
        assert_eq!(Role::Guard.purchase(),None);
        assert_eq!(Role::Medic.purchase().unwrap().1,6);
        assert_eq!(Role::Supplier.purchase().unwrap().2,4);
    }
}
