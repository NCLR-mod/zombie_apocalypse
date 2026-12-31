//! Original fictional survival equipment. Vanilla projectile collision handles
//! walls, mobs and damage; the mod never performs a manual hitscan or AoE.
use mod_api::*;
use std::sync::atomic::Ordering;
use crate::{RUNTIME, SERVER_TICK, item_stack, weapon_rules as rules};

pub(super) const LAUNCHER:&str=rules::FIELD_ID;
pub(super) const SCOUT:&str=rules::SCOUT_ID;
pub(super) const HEAVY:&str=rules::HEAVY_ID;
pub(super) const AMMO:&str=rules::FIELD_AMMO;
pub(super) const REINFORCED_AMMO:&str=rules::HEAVY_AMMO;
pub(super) const AXE:&str="zombie_apocalypse:rescue_axe";
pub(super) const PROJECTILE_TAG:&str="za_equipment_shot_v1";
pub(super) const BLADE: &str = "zombie_apocalypse:patrol_blade";

pub(super) struct LauncherPart;

fn ammunition(host:&dyn ServerHost,player:PlayerRef,role:rules::Launcher)->Option<(u32,ItemStack)>{
    // Only the main inventory/hotbar and the offhand count, not armor or cursor.
    backend_of(host)?.player_inventory_slots(player)?.into_iter()
        .filter(|(slot,_)| *slot<36 || *slot==40)
        .filter(|(_,stack)| stack.count()>0 && stack.item().id(host)==role.ammo())
        .min_by_key(|(slot,_)| *slot)
}

fn set_retry(uuid: u128, now: u64) {
    RUNTIME.lock().unwrap().weapon_cooldowns.insert(uuid,now.saturating_add(rules::FAILURE_DELAY));
}

fn fire(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) -> InteractionResult {
    if hand!=Hand::Main { return InteractionResult::Fail; }
    let mode=player.game_mode(host);
    if !matches!(mode,Some(GameMode::Survival|GameMode::Adventure|GameMode::Creative)) {
        return InteractionResult::Fail;
    }
    if player.entity().is_alive(host)!=Some(true) { return InteractionResult::Fail; }
    let creative=matches!(mode,Some(GameMode::Creative));
    let uuid=player.uuid();
    let now=SERVER_TICK.load(Ordering::Relaxed);
    if !rules::ready(now,RUNTIME.lock().unwrap().weapon_cooldowns.get(&uuid).copied()) {
        return InteractionResult::Fail;
    }
    let Some(living)=host.living(player.entity()) else { return InteractionResult::Fail };
    let Some(held)=living.hand_item(host,Hand::Main) else { return InteractionResult::Fail };
    let Some(role)=rules::Launcher::from_id(&held.item().id(host)) else{return InteractionResult::Fail};
    if held.count()!=1{return InteractionResult::Fail}
    let Some(slot)=player.selected_slot(host).and_then(|s|u32::try_from(s).ok()).filter(|s|*s<9)
        else { return InteractionResult::Fail };
    let cap=host.max_damage(held.item()).unwrap_or(role.durability());
    if !creative && (cap==0 || held.damage()>=cap) { return InteractionResult::Fail; }
    if !creative && ammunition(host,player,role).is_none() {
        set_retry(uuid,now);
        let lang=crate::player_lang(uuid);
        let msg=match (role,lang.as_str()){
            (rules::Launcher::Heavy,"zh")=>"缺少强化应急弹",
            (rules::Launcher::Heavy,"th")=>"ไม่มีกระสุนเสริมความแข็งแรง",
            (rules::Launcher::Heavy,_)=>"No reinforced rescue bolts",
            (_,"zh")=>"缺少应急弹",
            (_,"th")=>"ไม่มีกระสุนฉุกเฉิน",
            _=>"No rescue bolts",
        };
        let _=player.action_bar(host,Text::literal(msg));
        return InteractionResult::Fail;
    }

    // Create/configure the native projectile outside the item transaction.
    // Some engine backends restrict world mutations while a slot transaction
    // is open. No world tick occurs during this synchronous callback; a
    // rejected payment discards the projectile before it can travel.
    let Some(arrow_stack)=item_stack(host,"minecraft:arrow") else { return InteractionResult::Fail };
    let Ok(arrow_kind)=Identifier::parse("minecraft:arrow") else { return InteractionResult::Fail };
    let (damage,speed,spread)=role.stats();
    let Some(projectile)=host.spawn_projectile_from_rotation(living,&arrow_kind,&arrow_stack,0.,speed as _,spread as _) else {
        set_retry(uuid,now);
        return InteractionResult::Fail;
    };
    if !projectile.set_base_damage(host,damage as _) || !projectile.set_pickup(host,ArrowPickup::Disallowed) {
        let _=projectile.entity().discard(host);
        set_retry(uuid,now);
        return InteractionResult::Fail;
    }
    let _=projectile.entity().add_tag(host,PROJECTILE_TAG);
    let result=host.transaction(|host,_| {
        let current=host.living(player.entity()).and_then(|l| l.hand_item(host,Hand::Main)).ok_or(())?;
        if current!=held || player.selected_slot(host).and_then(|s|u32::try_from(s).ok())!=Some(slot) {
            return Err(());
        }
        if !creative {
            let (ammo_slot,ammo)=ammunition(host,player,role).ok_or(())?;
            if ammo_slot==slot { return Err(()); }
            player.set_inventory_slot(host,ammo_slot,ammo.shrink(1)).map_err(|_|())?;
            let next=rules::wear_after_shot(current.damage(),cap).map(|wear|{
                let mut stack=current.clone();
                stack.set_damage(wear);
                stack
            });
            player.set_inventory_slot(host,slot,next).map_err(|_|())?;
        }
        Ok(())
    });
    if result.is_err() {
        let _=projectile.entity().discard(host);
        set_retry(uuid,now);
        return InteractionResult::Fail;
    }
    {
        let mut rt=RUNTIME.lock().unwrap();
        rt.weapon_cooldowns.insert(uuid,now.saturating_add(role.delay()));
        let (band,ticks)=role.noise();
        rt.weapon_noise_until.entry(uuid).or_default().record(now,band,ticks);
        // The ordinary native arrow detector should not reclassify our
        // quiet shot as a loud one. Persistent tag is the primary guard;
        // the next scan also knows this fresh entity ID.
        rt.seen_projectiles.insert(projectile.entity().id());
    }
    match role{
        rules::Launcher::Scout=>{let _=player.entity().play_sound(host,"minecraft:entity.skeleton.shoot",0.65,1.25);}
        rules::Launcher::Field=>{let _=player.entity().play_sound(host,"minecraft:item.crossbow.shoot",0.85,1.1);}
        rules::Launcher::Heavy=>{let _=player.entity().play_sound(host,"minecraft:item.crossbow.shoot",1.,0.75);}
    }
    InteractionResult::SuccessServer
}

#[mod_api::horizon_part]
impl ItemPart for LauncherPart {
    fn use_item(&self, side: HostSide<'_>, e: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if e.hand!=Hand::Main { return None; }
        // A launcher inherits the stick's inert native use; accept the client
        // interaction so the authoritative server receives the main-hand use.
        let HostSide::Server(host)=side else { return Some(InteractionResult::Success) };
        let player=host.player(e.player)?;
        Some(fire(host,player,e.hand))
    }
    fn use_on(&self, side: HostSide<'_>, e: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host)=side else { return None };
        if e.hand!=Hand::Main { return None; }
        let player=host.player(e.player)?;
        Some(fire(host,player,e.hand))
    }
}
