//! Original fictional survival equipment. Vanilla projectile collision handles
//! walls, mobs and damage; the mod never performs a manual hitscan or AoE.
use mod_api::*;
use std::sync::atomic::Ordering;
use crate::{RUNTIME, SERVER_TICK, item_stack, weapon_rules as rules};

pub(super) const LAUNCHER: &str = "zombie_apocalypse:field_launcher";
pub(super) const AMMO: &str = "zombie_apocalypse:rescue_bolt";
pub(super) const BLADE: &str = "zombie_apocalypse:patrol_blade";

pub(super) struct LauncherPart;

fn ammunition(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32,ItemStack)> {
    // Only the main inventory/hotbar and the offhand count, not armor or cursor.
    backend_of(host)?.player_inventory_slots(player)?.into_iter()
        .filter(|(slot,_)| *slot<36 || *slot==40)
        .filter(|(_,stack)| stack.count()>0 && stack.item().id(host)==AMMO)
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
    if held.item().id(host)!=LAUNCHER || held.count()!=1 { return InteractionResult::Fail; }
    let Some(slot)=player.selected_slot(host).and_then(|s|u32::try_from(s).ok()).filter(|s|*s<9)
        else { return InteractionResult::Fail };
    let cap=host.max_damage(held.item()).unwrap_or(rules::LAUNCHER_DURABILITY);
    if !creative && (cap==0 || held.damage()>=cap) { return InteractionResult::Fail; }
    if !creative && ammunition(host,player).is_none() {
        set_retry(uuid,now);
        let lang=crate::player_lang(uuid);
        let msg=match lang.as_str() {
            "zh"=>"缺少应急弹",
            "th"=>"ไม่มีกระสุนฉุกเฉิน",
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
    let Some(projectile)=host.spawn_projectile_from_rotation(living,&arrow_kind,&arrow_stack,0.,2.1,3.) else {
        set_retry(uuid,now);
        return InteractionResult::Fail;
    };
    if !projectile.set_base_damage(host,2.7) || !projectile.set_pickup(host,ArrowPickup::Disallowed) {
        let _=projectile.entity().discard(host);
        set_retry(uuid,now);
        return InteractionResult::Fail;
    }
    let result=host.transaction(|host,_| {
        let current=host.living(player.entity()).and_then(|l| l.hand_item(host,Hand::Main)).ok_or(())?;
        if current!=held || player.selected_slot(host).and_then(|s|u32::try_from(s).ok())!=Some(slot) {
            return Err(());
        }
        if !creative {
            let (ammo_slot,ammo)=ammunition(host,player).ok_or(())?;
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
        rt.weapon_cooldowns.insert(uuid,now.saturating_add(rules::SHOT_DELAY));
        rt.weapon_noise_until.insert(uuid,now.saturating_add(rules::LOUD_TICKS));
    }
    let _=player.entity().play_sound(host,"minecraft:item.crossbow.shoot",0.85,1.1);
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
