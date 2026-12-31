//! A craftable field dressing reduces partial exposure, without curing
//! active infection or interfering with the native cure items.
use mod_api::*;
use std::sync::atomic::Ordering;
use crate::{RUNTIME,SERVER_TICK,INFECTION_ID,has_effect,survival_target,player_lang,medical_rules as rules,persistence};

pub(super) const DRESSING:&str="zombie_apocalypse:field_dressing";
pub(super) struct DressingPart;

fn feedback(host:&mut dyn ServerHost,p:PlayerRef,active:bool,hits:u32){
    let lang=player_lang(p.uuid());
    let msg=match (active,hits,lang.as_str()){
        (true,_,"zh")=>"感染已发作，敷料无效，请使用金苹果或抗生素。".to_owned(),
        (true,_,"th")=>"ติดเชื้อแล้ว ต้องใช้แอปเปิลทองหรือยาปฏิชีวนะ".to_owned(),
        (true,_,_)=>"Active infection requires a golden apple or antibiotics.".to_owned(),
        (false,0,"zh")=>"目前没有感染风险，无需使用敷料。".to_owned(),
        (false,0,"th")=>"ไม่มีความเสี่ยงติดเชื้อ ไม่ต้องใช้ผ้าปิดแผล".to_owned(),
        (false,0,_)=>"No exposure to treat.".to_owned(),
        (false,n,"zh")=>format!("感染风险：{n}/5"),
        (false,n,"th")=>format!("ความเสี่ยงติดเชื้อ: {n}/5"),
        (false,n,_)=>format!("Infection exposure: {n}/5"),
    };
    let _=p.action_bar(host,Text::literal(msg));
}
fn use_dressing(host:&mut dyn ServerHost,player:PlayerRef)->InteractionResult{
    if !survival_target(host,player){return InteractionResult::Fail}
    let uuid=player.uuid();
    let now=SERVER_TICK.load(Ordering::Relaxed);
    if RUNTIME.lock().unwrap().dressing_cooldowns.get(&uuid).is_some_and(|until|now<*until){return InteractionResult::Fail}
    let Some(living)=host.living(player.entity()) else{return InteractionResult::Fail};
    let active=has_effect(host,living,INFECTION_ID);
    let (hits,pending)={
        let rt=RUNTIME.lock().unwrap();
        (rt.infection_hits.get(&uuid).copied().unwrap_or(0),rt.pending_infect.contains(&uuid)||rt.infected.contains(&uuid))
    };
    let Some(next)=rules::treat_partial(hits,active,pending) else{
        feedback(host,player,active||pending,hits);
        return InteractionResult::Fail
    };
    let Some(slot)=player.selected_slot(host).and_then(|s|u32::try_from(s).ok()).filter(|s|*s<9)
        else{return InteractionResult::Fail};
    let result=host.transaction(|host,_|{
        let held=host.living(player.entity()).and_then(|l|l.hand_item(host,Hand::Main)).ok_or(())?;
        if held.count()==0 || held.item().id(host)!=DRESSING
            || player.selected_slot(host).and_then(|s|u32::try_from(s).ok())!=Some(slot){return Err(())}
        player.set_inventory_slot(host,slot,held.shrink(1)).map_err(|_|())?;
        Ok(())
    });
    if result.is_err(){return InteractionResult::Fail}
    {
        let mut rt=RUNTIME.lock().unwrap();
        rt.dressing_cooldowns.insert(uuid,now.saturating_add(8));
        if next==0{rt.infection_hits.remove(&uuid);}
        else{rt.infection_hits.insert(uuid,next);}
    }
    let _=persistence::checkpoint(host,false);
    let _=player.entity().play_sound(host,"minecraft:item.armor.equip_leather",0.8,1.0);
    let lang=player_lang(uuid);
    let msg=match lang.as_str(){
        "zh"=>format!("敷料处理完成：感染风险 {next}/5"),
        "th"=>format!("ปิดแผลแล้ว ความเสี่ยงติดเชื้อ {next}/5"),
        _=>format!("Field dressing applied: exposure {next}/5"),
    };
    let _=player.action_bar(host,Text::literal(msg));
    InteractionResult::SuccessServer
}

#[mod_api::horizon_part]
impl ItemPart for DressingPart {
    fn use_item(&self,side:HostSide<'_>,e:&mut UseItemEvent<'_>)->Option<InteractionResult>{
        if e.hand!=Hand::Main{return None}
        let HostSide::Server(host)=side else{return Some(InteractionResult::Success)};
        let player=host.player(e.player)?;
        Some(use_dressing(host,player))
    }
    fn use_on(&self,side:HostSide<'_>,e:&mut UseOnEvent<'_>)->Option<InteractionResult>{
        if e.hand!=Hand::Main{return None}
        let HostSide::Server(host)=side else{return None};
        let player=host.player(e.player)?;
        Some(use_dressing(host,player))
    }
}
