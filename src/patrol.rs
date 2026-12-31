//! An original survivor-radio event: a visibly equipped infected patrol
//! occasionally carries a small supply cache. No extra chunks, copied models
//! or artificial terrain changes.
use mod_api::*;
use horizon_core::nbt::Compound;
use crate::{RUNTIME,block_id,day_from_time,tick_of_day,stage_for_day,same_dimension,survival_target,item_stack,
    safe_spawn_at,horde_ring_point,player_lang,player_of_entity,patrol_rules as rules};

const OVERWORLD:&str="minecraft:overworld";


#[derive(Default)]
pub(super) struct PatrolRuntime {
    loaded:bool,
    blocked:bool,
    last:Option<rules::Record>,
    attempt_day:i64,
    attempts:u8,
}
fn path()->Option<ConfigPath>{ConfigPath::new("infected-patrol-v1.dat").ok()}

fn load(host:&mut dyn ServerHost){
    if RUNTIME.lock().unwrap().patrol.loaded{return}
    let Some(path)=path() else{return};
    let bytes=host.world_data_files().read(&path).ok();
    let record=bytes.as_deref().and_then(rules::Record::decode);
    let mut rt=RUNTIME.lock().unwrap();
    rt.patrol.loaded=true;
    rt.patrol.blocked=bytes.is_some()&&record.is_none();
    rt.patrol.last=record;
}
fn store(host:&mut dyn ServerHost,record:rules::Record)->bool{
    let (Some(path),Some(bytes))=(path(),record.encode()) else{return false};
    if !host.world_data_files().write(&path,&bytes).is_ok(){return false}
    RUNTIME.lock().unwrap().patrol.last=Some(record);
    true
}

fn candidate(host:&dyn ServerHost,level:LevelRef,near:&[[f64;3]],center:[f64;3])->Option<[f64;3]>{
    // Only naturally supported open positions; never create a block or open a
    // cave by force. The native zombie handles collisions and pathfinding.
    for _ in 0..rules::PROBES {
        let at=horde_ring_point(center,rules::MIN_RADIUS,rules::MAX_RADIUS);
        let Some(pos)=safe_spawn_at(host,level,at) else{continue};
        if near.iter().any(|p|crate::rules::dist2(*p,pos)<18.*18.) {continue}
        let [x,y,z]=pos.map(|v|v.floor() as i32);
        if !matches!(block_id(host,level,[x,y-1,z]).as_deref(),
            Some("minecraft:grass_block"|"minecraft:dirt"|"minecraft:coarse_dirt"|"minecraft:podzol"|
            "minecraft:stone"|"minecraft:sand"|"minecraft:red_sand"|"minecraft:gravel"|"minecraft:snow_block")) {continue}
        if level.can_see_sky(host,[x,y+1,z])!=Some(true){continue}
        if (2..=6).any(|dy|!level.is_loaded(host,[x,y+dy,z]) ||
            !matches!(block_id(host,level,[x,y+dy,z]).as_deref(),Some("minecraft:air"|"minecraft:cave_air"))) {continue}
        if !level.entities_in(host,[pos[0]-0.65,pos[1],pos[2]-0.65],
            [pos[0]+0.65,pos[1]+2.2,pos[2]+0.65]).is_some_and(|list|
                list.into_iter().all(|e|host.living(e).is_none())){continue}
        return Some(pos)
    }
    None
}

pub(super) fn tick(host:&mut dyn ServerHost,players:&[PlayerRef],now:u64){
    if now%rules::TICK_INTERVAL!=0{return}
    let Some(level)=host.level(OVERWORLD) else{return};
    let Some(time)=level.day_time(host) else{return};
    let day=day_from_time(time);
    if !rules::scheduled(day){return}
    load(host);
    {
        let rt=RUNTIME.lock().unwrap();
        if rt.patrol.blocked || !rules::eligible(day,tick_of_day(time),rt.patrol.last,rt.horde.active)
            || (rt.patrol.attempt_day==day && rt.patrol.attempts>=rules::MAX_ATTEMPTS){return}
    }
    let mut nearby:Vec<_>=players.iter().copied().filter(|p|same_dimension(p,host,OVERWORLD)&&survival_target(host,*p))
        .filter_map(|p|p.entity().position(host).filter(|pos|pos.iter().all(|v|v.is_finite())).map(|pos|(p,pos))).collect();
    nearby.sort_unstable_by_key(|(p,_)|p.uuid());
    if nearby.is_empty(){return}
    let prior={
        let mut rt=RUNTIME.lock().unwrap();
        if rt.patrol.attempt_day!=day{rt.patrol.attempt_day=day;rt.patrol.attempts=0;}
        rt.patrol.attempts+=1;
        rt.patrol.last
    };
    let i=(day as usize).wrapping_add((now/rules::TICK_INTERVAL) as usize)%nearby.len();
    let (target,center)=nearby[i];
    let positions:Vec<_>=nearby.iter().map(|(_,pos)|*pos).collect();
    let Some(at)=candidate(host,level,&positions,center) else{return};
    let record=rules::Record{day,claimed:false};
    // The durable high-water mark is charged before spawning. If the engine
    // cannot save it, do not spawn a repeatable reward carrier.
    let unchanged={RUNTIME.lock().unwrap().patrol.last==prior};
    if !unchanged||!store(host,record){return}
    let tag=rules::day_tag(day);
    let role=rules::Role::choose(day,level.seed(host).unwrap_or(0));
    let markers=[rules::ELITE_TAG,role.tag(),tag.as_str(),crate::combat::KIT_TAG];
    let mut nbt=Compound::new();
    nbt.insert("Tags".into(),Tag::List(markers.into_iter()
        .map(|t|Tag::String(t.into())).collect()));
    let Some(id)=host.summon(OVERWORLD,"minecraft:zombie",at,nbt) else{return};
    let Some(e)=host.entity(id) else{return};
    for t in markers{let _=e.add_tag(host,t);}
    if !e.tags(host).is_some_and(|tags|markers.iter().all(|marker|tags.iter().any(|t|t.as_str()==*marker))){
        let _=e.discard(host);return
    }
    // Native armor and held items; the shared combat system handles ranged
    // behavior and collision. Roll-marker prevents random combat kit overlays.
    if let Some(living)=host.living(e){
        for (slot,item) in [(EquipmentSlot::Head,Some(role.helmet())),
            (EquipmentSlot::Chest,Some(role.chest())),(EquipmentSlot::MainHand,role.held()),
            (EquipmentSlot::OffHand,None)] {
            let stack=item.and_then(|id|item_stack(host,id));
            let _=living.set_equipment(host,slot,stack);
        }
    }
    let _=e.set_glowing(host,true);
    if let (Some(mob),Some(living))=(host.mob(e),host.living(target.entity())){
        let _=mob.set_target(host,Some(living));
    }
    for (p,_) in nearby {
        let [x,y,z]=at.map(|v|v.floor() as i32);
        let lang=player_lang(p.uuid());
        let label=match (role,lang.as_str()){
            (rules::Role::Armored,"zh")=>"重甲感染者（金头盔）",
            (rules::Role::Runner,"zh")=>"疾行感染者（皮革甲）",
            (rules::Role::Carrier,"zh")=>"弩手感染者（锁链头盔）",
            (rules::Role::Finale,"zh")=>"百日决战·精英感染者（钻石头盔）",
            (rules::Role::Armored,"th")=>"ผู้ติดเชื้อเกราะหนัก",
            (rules::Role::Runner,"th")=>"ผู้ติดเชื้อวิ่งเร็ว",
            (rules::Role::Carrier,"th")=>"ผู้ติดเชื้อถือหน้าไม้",
            (rules::Role::Finale,"th")=>"ศึกวันที่ 100",
            (rules::Role::Armored,_)=>"Armored infected (gold helmet)",
            (rules::Role::Runner,_)=>"Runner infected (leather armor)",
            (rules::Role::Carrier,_)=>"Crossbow infected (chain helmet)",
            (rules::Role::Finale,_)=>"Day 100 champion (diamond helmet)",
        };
        let msg=match lang.as_str(){
            "zh"=>format!("幸存者电台：{label}，坐标 {x}, {y}, {z}。今日击杀可获得专属补给。"),
            "th"=>format!("วิทยุผู้รอดชีวิต: {label} พิกัด {x}, {y}, {z} กำจัดภายในวันนี้"),
            _=>format!("Survivor radio: {label} at {x}, {y}, {z}. Defeat it today for special supplies."),
        };
        let _=p.tell(host,Text::literal(msg));
        let _=p.action_bar(host,Text::literal(label));

    }
}

pub(super) fn reward(host:&mut dyn ServerHost,event:&mut LivingDropsEvent<'_>){
    if event.kind!="minecraft:zombie"{return}
    let Some(e)=host.entity(event.entity) else{return};
    let Some(tags)=e.tags(host) else{return};
    let Some(role)=rules::Role::from_tags(&tags) else{return};
    let Some(p)=player_of_entity(host,event.source.causing) else{return};
    if !survival_target(host,p)||!same_dimension(&p,host,OVERWORLD){return}
    let Some(level)=e.level(host) else{return};
    if p.level(host)!=Some(level){return}
    let Some(time)=level.day_time(host) else{return};
    let day=day_from_time(time);
    if !role.valid_for_day(day){return}
    load(host);
    let record={
        let rt=RUNTIME.lock().unwrap();
        if rt.patrol.blocked{return}
        let Some(r)=rt.patrol.last else{return};
        if !tags.iter().any(|tag|rules::can_claim(r,day,tag)){return}
        r
    };
    let Some(pos)=e.position(host) else{return};
    let mut reward=Vec::new();
    for (item,count) in role.reward(stage_for_day(day)){
        let Some(mut stack)=item_stack(host,item) else{return};
        let _=stack.set_count(count);
        if stack.count()!=count{return}
        reward.push(ItemDrop::new(stack,pos,[0.,0.2,0.],10));
    }
    // Prepare all three rewards before consuming the one-shot claim marker.
    // Native drop handling then emits them together with regular zombie loot.
    if !store(host,rules::Record{claimed:true,..record}){return}
    event.drops.extend(reward);
    let lang=player_lang(p.uuid());
    let msg=match (role,lang.as_str()){
        (rules::Role::Finale,"zh")=>"百日决战已完成！生存继续，特殊装备已掉落。",
        (rules::Role::Finale,"th")=>"ผ่านศึกวันที่ 100 แล้ว การเอาชีวิตรอดยังดำเนินต่อไป",
        (rules::Role::Finale,_)=>"Day 100 challenge complete! Survival continues; special equipment dropped.",
        (_,"zh")=>"电台报告：特殊感染者已清除，补给已掉落。",
        (_,"th")=>"กำจัดผู้ติดเชื้อพิเศษแล้ว มีเสบียงตกอยู่",
        _=>"Patrol eliminated. Medical and ammunition supplies dropped.",
    };
    let _=p.action_bar(host,Text::literal(msg));
}
