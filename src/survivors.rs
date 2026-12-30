//! Original native survivor camp residents and emergency exchange.
//! No artificial chunk loads: only resident structure starts and nearby players.
use mod_api::*;
use horizon_core::nbt::Compound;
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use crate::{RUNTIME, block_id, block_collides, entity_kind, is_infector, item_stack, same_dimension, survival_target};
use crate::survivor_rules::{self as rules, Role};

const OVERWORLD:&str="minecraft:overworld";
const STATION:&str="zombie_apocalypse:survivor_station";

fn camp_path(chunk:[i32;2])->Option<ConfigPath> {
    ConfigPath::new(&format!("survivor-camp-v1-{}-{}.dat",chunk[0],chunk[1])).ok()
}
fn camp_tag(chunk:[i32;2],role:Role)->String {
    format!("za_camp_{}_{}_{}",chunk[0],chunk[1],role.bit())
}
fn marker(host:&mut dyn ServerHost,path:&ConfigPath)->Option<u8> {
    match host.world_data_files().read(path) {
        Ok(data)=>rules::decode(&data),
        // An absent file is the initial state. A successful reservation write
        // is mandatory before any entities are created.
        Err(_)=>Some(0),
    }
}
fn reserve(host:&mut dyn ServerHost,path:&ConfigPath,mask:u8)->bool {
    host.world_data_files().write(path,&rules::encode(mask)).is_ok()
}
fn clear_spawn(host:&dyn ServerHost,level:LevelRef,foot:[i32;3],role:Role)->bool {
    let radius=if role==Role::Guard {1} else {0};
    let height=if role==Role::Guard {3} else {2};
    for dx in -radius..=radius {
        for dz in -radius..=radius {
            let ground=[foot[0]+dx,foot[1]-1,foot[2]+dz];
            if !level.is_loaded(host,ground) || !block_collides(host,level,ground) {return false}
            for dy in 0..height {
                let p=[foot[0]+dx,foot[1]+dy,foot[2]+dz];
                if !level.is_loaded(host,p) || !matches!(block_id(host,level,p).as_deref(),Some("minecraft:air"|"minecraft:cave_air")) {
                    return false;
                }
            }
        }
    }
    matches!(block_id(host,level,[foot[0],foot[1]-1,foot[2]]).as_deref(),
        Some("minecraft:stone_bricks"|"minecraft:gray_concrete"|"minecraft:white_concrete"|"minecraft:mossy_cobblestone"|"minecraft:cracked_stone_bricks"))
}
fn location(host:&dyn ServerHost,level:LevelRef,bounds:[i32;6],role:Role)->Option<[f64;3]> {
    if bounds[3]-bounds[0]<8 || bounds[5]-bounds[2]<8 { return None; }
    let cx=bounds[0]+(bounds[3]-bounds[0])/2;
    let cz=bounds[2]+(bounds[5]-bounds[2])/2;
    let grid=[0,-3,3,-6,6];
    let phase=((crate::SERVER_TICK.load(Ordering::Relaxed)/100)
        .wrapping_mul(7).wrapping_add(u64::from(role.bit())*3)%25) as usize;
    // Search all 25 floor candidates but at most seven elevated/low fallbacks
    // per tick; repeated failed attempts rotate their order through the plot.
    let fallback=[2,0,3][(phase/5)%3];
    for i in 0..32 {
        let j=(phase+i)%25;
        let dx=grid[j/5];
        let dz=grid[j%5];
        let y=if i<25 {1} else {fallback};
        let x=cx+dx;
        let z=cz+dz;
        if x<=bounds[0]+1 || x>=bounds[3]-1 || z<=bounds[2]+1 || z>=bounds[5]-1 {continue}
        let foot=[x,bounds[1]+y,z];
        if !clear_spawn(host,level,foot,role) {continue}
        let at=[x as f64+0.5,foot[1] as f64,z as f64+0.5];
        let spread=if role==Role::Guard {1.2} else {0.7};
        let empty=level.entities_in(host,[at[0]-spread,at[1],at[2]-spread],
            [at[0]+spread,at[1]+3.,at[2]+spread]).is_some_and(|list|
                list.into_iter().all(|e|host.living(e).is_none()));
        if empty {return Some(at)}
    }
    None
}
fn spawn_one(host:&mut dyn ServerHost,level:LevelRef,chunk:[i32;2],bounds:[i32;6])->bool {
    {
        let rt=RUNTIME.lock().unwrap();
        if rt.completed_camps.contains(&chunk) {return false}
    }
    let Some(path)=camp_path(chunk) else {return false};
    let Some(mask)=marker(host,&path) else {return false};
    let Some(role)=rules::next_role(mask) else {
        RUNTIME.lock().unwrap().completed_camps.insert(chunk);
        return false;
    };
    let tag=camp_tag(chunk,role);
    // If a prior interrupted save already contains the resident, don't duplicate it.
    let lo=[bounds[0] as f64-8.,bounds[1] as f64-4.,bounds[2] as f64-8.];
    let hi=[bounds[3] as f64+8.,bounds[4] as f64+8.,bounds[5] as f64+8.];
    if level.entities_in(host,lo,hi).is_some_and(|list|list.into_iter().any(|e|
        e.tags(host).is_some_and(|tags|tags.iter().any(|t|t==&tag)))) {
        let _=reserve(host,&path,mask|role.bit());
        return false;
    }
    let Some(at)=location(host,level,bounds,role) else {return false};
    // Reserve before spawn so a crash or restart cannot farm replacement NPCs.
    let new_mask=mask|role.bit();
    if !reserve(host,&path,new_mask) {return false}
    let kind=if role==Role::Guard {"minecraft:iron_golem"} else {"minecraft:villager"};
    let mut nbt=Compound::new();
    nbt.insert("PersistenceRequired".into(),Tag::Byte(1));
    nbt.insert("Tags".into(),Tag::List(vec![Tag::String(role.tag().into()),Tag::String(tag.as_str().into())]));
    let Some(id)=host.summon(OVERWORLD,kind,at,nbt) else {
        // A confirmed spawn failure can release the reservation; if writing
        // fails, leave it reserved rather than spawning duplicates.
        let _=reserve(host,&path,mask);
        return false;
    };
    if let Some(e)=host.entity(id) {
        let _=e.add_tag(host,role.tag());
        let _=e.add_tag(host,&tag);
        // Don't leave an unrecognized villager that can never use its supply
        // role. Only a positively observed missing tag triggers a rollback.
        if e.tags(host).is_some_and(|tags|!tags.iter().any(|t|t==role.tag())||!tags.iter().any(|t|t==&tag)) {
            let _=e.discard(host);
            if e.is_alive(host)!=Some(true) {let _=reserve(host,&path,mask);}
            return false;
        }
        if let Some(merchant)=host.merchant(e) {
            let profession=if role==Role::Medic {"minecraft:cleric"} else {"minecraft:weaponsmith"};
            let _=merchant.set_profession(host,profession);
        }
    }
    if new_mask==rules::COMPLETE {RUNTIME.lock().unwrap().completed_camps.insert(chunk);}
    true
}

pub(super) fn tick(host:&mut dyn ServerHost,players:&[PlayerRef],now:u64) {
    let Some(level)=host.level(OVERWORLD) else {return};
    let near:Vec<[f64;3]>=players.iter().copied().filter(|p|same_dimension(p,host,OVERWORLD)&&survival_target(host,*p))
        .filter_map(|p|p.entity().position(host)).collect();
    if near.is_empty(){return}
    // Only one resident-structure query every five seconds, maximum two new NPCs.
    if now%100==0 {
        let mut near_station=false;
        if let Some(starts)=level.loaded_structure_bounds(host,STATION) {
            let mut count=0;
            for start in starts.into_iter().filter(|start|start.structure==STATION) {
                let Some(bounds)=start.piece_bounds.first().copied() else {continue};
                let cx=(bounds[0] as f64+bounds[3] as f64)*0.5;
                let cz=(bounds[2] as f64+bounds[5] as f64)*0.5;
                if !near.iter().any(|p|(p[0]-cx).hypot(p[2]-cz)<=48. && (p[1]-bounds[1] as f64).abs()<32.){continue}
                near_station=true;
                if spawn_one(host,level,start.chunk,bounds){count+=1;}
                if count>=2 {break}
            }
        }
        RUNTIME.lock().unwrap().camp_near_until=if near_station {now.saturating_add(110)} else {0};
    }
    // Native golems provide the actual melee attack and navigation. Encourage
    // only camp guards to recognize the mod's custom infection variants.
    if now%40!=0 || RUNTIME.lock().unwrap().camp_near_until<now {return}
    let mut seen=HashSet::new();
    let mut processed=0;
    for p in near {
        let Some(list)=level.entities_in(host,p.map(|v|v-40.),p.map(|v|v+40.)) else {continue};
        let infected:Vec<_>=list.iter().copied().filter_map(|e|
            (e.is_alive(host)==Some(true)&&entity_kind(host,e).is_some_and(|k|is_infector(&k)))
                .then(||e.position(host).map(|pos|(e,pos))).flatten()).collect();
        if infected.is_empty(){continue}
        for e in list {
            if processed>=4 {return}
            if !seen.insert(e.id()) || entity_kind(host,e).as_deref()!=Some("minecraft:iron_golem")
                || !e.tags(host).is_some_and(|tags|tags.iter().any(|t|t==Role::Guard.tag())) {continue}
            let Some(pos)=e.position(host) else {continue};
            let Some(mob)=host.mob(e) else {continue};
            let best=infected.iter().filter_map(|(target,at)|{
                let d=(pos[0]-at[0]).powi(2)+(pos[1]-at[1]).powi(2)+(pos[2]-at[2]).powi(2);
                (d.is_finite() && d<=16.*16.).then_some((*target,d))
            }).min_by(|a,b|a.1.total_cmp(&b.1));
            if let Some(target)=best.and_then(|(e,_)|host.living(e)){
                let _=mob.set_target(host,Some(target));
            }
            processed+=1;
        }
    }
}

fn supply_trade(host:&mut dyn ServerHost,player:PlayerRef,role:Role)->InteractionResult {
    let Some((id,price,amount))=role.purchase() else {return InteractionResult::Fail};
    let now=crate::SERVER_TICK.load(Ordering::Relaxed);
    let uuid=player.uuid();
    if RUNTIME.lock().unwrap().supply_cooldowns.get(&uuid).is_some_and(|t|*t>now) {return InteractionResult::Fail}
    if !matches!(player.game_mode(host),Some(GameMode::Survival|GameMode::Adventure)) {return InteractionResult::Fail}
    let Some(slot)=player.selected_slot(host).and_then(|s|u32::try_from(s).ok()).filter(|s|*s<9) else {return InteractionResult::Fail};
    let Some(mut product)=item_stack(host,id) else {return InteractionResult::Fail};
    let _=product.set_count(amount);
    if product.count()!=amount {return InteractionResult::Fail}
    let result=host.transaction(|host,tx|{
        let held=host.living(player.entity()).and_then(|l|l.hand_item(host,Hand::Main)).ok_or(())?;
        if held.item().id(host)!="minecraft:emerald" || held.count()<price {return Err(())}
        if held.count()==price {
            // Exact payment frees the hand slot even if every other slot is full.
            player.set_inventory_slot(host,slot,Some(product.clone())).map_err(|_|())?;
            return Ok(());
        }
        player.set_inventory_slot(host,slot,held.shrink(price)).map_err(|_|())?;
        let resource=ItemResource::of(&product);
        let mut left=amount;
        for empty in [false,true] {
            for dst in 0..36 {
                let place=ItemPlace::PlayerSlot {player:player.uuid(),slot:dst};
                if place.stack(host).is_none()!=empty {continue}
                left=left.saturating_sub(place.insert(host,tx,&resource,left));
                if left==0 {return Ok(())}
            }
        }
        Err(())
    });
    let lang=crate::player_lang(uuid);
    if result.is_ok() {
        RUNTIME.lock().unwrap().supply_cooldowns.insert(uuid,now.saturating_add(10));
        let _=player.entity().play_sound(host,"minecraft:entity.villager.yes",1.,1.);
        let msg=match lang.as_str(){
            "zh"=>format!("交易成功：消耗 {} 绿宝石",price),
            "th"=>format!("แลกเปลี่ยนสำเร็จ: ใช้มรกต {} เม็ด",price),
            _=>format!("Trade completed: {} emeralds",price),
        };
        let _=player.action_bar(host,Text::literal(msg));
        InteractionResult::SuccessServer
    } else {
        let msg=match lang.as_str(){
            "zh"=>format!("需要 {} 绿宝石及背包空间",price),
            "th"=>format!("ต้องมีมรกต {} เม็ดและพื้นที่เก็บของ",price),
            _=>format!("Need {} emeralds and inventory space",price),
        };
        let _=player.action_bar(host,Text::literal(msg));
        InteractionResult::Fail
    }
}

pub(super) fn interact(side:HostSide<'_>,event:&mut EntityInteractEvent<'_>)->Option<InteractionResult>{
    let HostSide::Server(host)=side else {return None};
    if event.kind!="minecraft:villager" || event.hand!=Hand::Main {return None}
    let npc=host.entity(u32::try_from(event.entity).ok()?)?;
    if npc.is_alive(host)!=Some(true){return None}
    let tags=npc.tags(host)?;
    let role=[Role::Medic,Role::Supplier].into_iter().find(|r|tags.iter().any(|t|t==r.tag()))?;
    let player=host.players().acting_player()?;
    if player.level(host)!=npc.level(host){return None}
    let a=player.entity().position(host)?;
    let b=npc.position(host)?;
    if (a[0]-b[0]).powi(2)+(a[1]-b[1]).powi(2)+(a[2]-b[2]).powi(2)>36. {return None}
    if !event.stack.is_some_and(|st|st.item().id(host)=="minecraft:emerald") {
        let lang=crate::player_lang(player.uuid());
        let hint=match (role,lang.as_str()) {
            (Role::Medic,"zh")=>"医师：手持 6 绿宝石可换抗生素",
            (Role::Medic,"th")=>"แพทย์: ถือมรกต 6 เม็ดเพื่อแลกยาปฏิชีวนะ",
            (Role::Medic,_)=>"Medic: hold 6 emeralds to exchange for antibiotics",
            (Role::Supplier,"zh")=>"补给员：手持 3 绿宝石可换 4 应急弹",
            (Role::Supplier,"th")=>"ผู้จัดเสบียง: ถือมรกต 3 เม็ดเพื่อแลกลูกดอก 4 ลูก",
            _=>"Supplier: hold 3 emeralds to exchange for 4 rescue bolts",
        };
        let _=player.action_bar(host,Text::literal(hint));
        // Normal interaction stays native villager trading.
        return None;
    }
    Some(supply_trade(host,player,role))
}
