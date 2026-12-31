//! Bounded zombie combat controller. Native navigation, mining and projectiles
//! remain responsible for movement, block permissions and hit detection.
use super::*;
use crate::rules::{self, Kit, ShotAction, ShotClock};
use mod_api::{ArrowPickup, MobRef};

pub(super) const KIT_TAG: &str = "za_combat_kit_v1";
const MEMORY_TICKS: u64 = 100;
const HORDE_RANGE: f64 = 155.;
const SHIELD_RECOVERY: u64 = 45;

#[derive(Clone)]
pub(crate) struct Brain {
    uuid: u128,
    last_update: u64,
    last_pos: [f64; 3],
    stalled: u64,
    target: Option<u128>,
    last_seen: u64,
    next_nav: u64,
    next_target: u64,
    mining: bool,
    next_place: u64,
    next_jump: u64,
    shot: ShotClock,
    ranged: bool,
    ranged_weapon: Option<bool>,
    guard_until: u64,
    next_guard: u64,
    checked_kit: bool,
}
impl Brain {
    fn new(uuid: u128, now: u64, pos: [f64; 3]) -> Self {
        Self {
            uuid, last_update: now, last_pos: pos, stalled: 0, target: None,
            last_seen: 0, next_nav: 0, next_target: 0, mining: false,
            next_place: 0, next_jump: 0, shot: ShotClock::default(),
            ranged: false, ranged_weapon: None, guard_until: 0, next_guard: 0, checked_kit: false,
        }
    }
    fn track_progress(&mut self, now: u64, pos: [f64; 3]) {
        let elapsed = now.saturating_sub(self.last_update).min(15);
        if rules::dist2(pos, self.last_pos) < 0.0225 {
            self.stalled = self.stalled.saturating_add(elapsed);
        } else {
            self.stalled = 0;
        }
        self.last_update = now;
        self.last_pos = pos;
    }
}

#[derive(Clone, Copy)]
struct Target {
    player: PlayerRef,
    level: LevelRef,
    uuid: u128,
    pos: [f64; 3],
    eye: [f64; 3],
    noise_range: f64,
}
fn players(host: &dyn ServerHost, all: &[PlayerRef], now: u64) -> Vec<Target> {
    let (noise,loud) = {
        let rt=RUNTIME.lock().unwrap();
        (rt.noise_until.clone(),rt.weapon_noise_until.clone())
    };
    all.iter().copied().filter_map(|p| {
        if !survival_target(host, p) { return None; }
        let e = p.entity();
        let pos = e.position(host)?;
        let eye = e.eye_position(host).unwrap_or([pos[0], pos[1] + 1.62, pos[2]]);
        let steps=if noise.get(&p.uuid()).is_some_and(|t|*t>=now){
            ZombieApocalypse::noise_radius(host,p)
        }else{0.};
        let noise_range=steps.max(loud.get(&p.uuid()).map(|entry|entry.range(now)).unwrap_or(0.));
        Some(Target { player: p, level: p.level(host)?, uuid: p.uuid(), pos, eye, noise_range })
    }).collect()
}

fn visible(host: &dyn ServerHost, level: LevelRef, eye: [f64; 3], target: Target) -> bool {
    level.line_of_sight(host, eye, target.eye) == Some(true)
}
fn choose_target(host: &dyn ServerHost, level: LevelRef, pos: [f64; 3], eye: [f64; 3],
                 targets: &[Target], brain: &Brain, stage: i32, horde: bool, now: u64)
                 -> Option<(Target, bool, f64)> {
    let normal = rules::follow_range(stage);
    let radius = if horde { HORDE_RANGE } else { normal };
    if let Some(t) = targets.iter().copied().find(|t| t.level == level && Some(t.uuid) == brain.target) {
        let d2 = rules::dist2(pos, t.pos);
        if d2 <= (radius.max(t.noise_range) + 4.).powi(2) {
            let seen = (!horde || d2 <= 40.*40.) && visible(host, level, eye, t);
            let heard = t.noise_range > 0. && d2 <= t.noise_range.powi(2);
            if seen || heard || horde || now.saturating_sub(brain.last_seen) <= MEMORY_TICKS {
                return Some((t, seen, d2));
            }
        }
    }
    let mut nearby: Vec<(Target, f64)> = targets.iter().copied()
        .filter(|p| p.level == level)
        .filter_map(|p| {
            let d = rules::dist2(pos, p.pos);
            let r = radius.max(p.noise_range);
            (d.is_finite() && d <= r*r).then_some((p,d))
        }).collect();
    nearby.sort_by(|a,b| a.1.total_cmp(&b.1));
    for (p,d) in nearby.into_iter().take(4) {
        let seen = (!horde || d <= 40.*40.) && visible(host, level, eye, p);
        if seen || horde || (p.noise_range > 0. && d <= p.noise_range.powi(2)) {
            return Some((p,seen,d));
        }
    }
    None
}

fn vanilla_equipment_kind(kind: &str) -> bool {
    // The custom infection models do not yet have held-item attachment points.
    matches!(kind, "minecraft:zombie" | "minecraft:husk" | "minecraft:zombie_villager")
}
fn equip_once(host: &mut dyn ServerHost, e: EntityRef, living: LivingRef, kind: &str, stage: i32, brain: &mut Brain) {
    if brain.checked_kit { return; }
    brain.checked_kit = true;
    if !vanilla_equipment_kind(kind) { return; }
    let Some(tags) = e.tags(host) else { return };
    if tags.iter().any(|t| t == KIT_TAG) { return; }
    // Save the roll marker even for an empty kit so a chunk reload never grants
    // extra gear, and leave natural/other-mod equipment alone.
    if !e.add_tag(host, KIT_TAG) { return; }
    let roll = ((brain.uuid as u64) ^ ((brain.uuid >> 64) as u64)).wrapping_mul(0x9e3779b97f4a7c15);
    let role = rules::kit_for(stage, (roll >> 32) as u32);
    let main = match role {
        Kit::Sword | Kit::Shield => Some("minecraft:stone_sword"),
        Kit::Miner => Some(if stage >= 7 { "minecraft:iron_pickaxe" } else { "minecraft:wooden_pickaxe" }),
        Kit::Bow => Some("minecraft:bow"),
        Kit::Crossbow => Some("minecraft:crossbow"),
        Kit::None => None,
    };
    if living.equipment(host, EquipmentSlot::MainHand).is_none() {
        if let Some(stack) = main.and_then(|id| item_stack(host, id)) {
            let _ = living.set_equipment(host, EquipmentSlot::MainHand, Some(stack));
        }
    }
    if role == Kit::Shield && living.equipment(host, EquipmentSlot::OffHand).is_none() {
        if let Some(stack) = item_stack(host, "minecraft:shield") {
            let _ = living.set_equipment(host, EquipmentSlot::OffHand, Some(stack));
        }
    }
}

fn stop_mining(host: &mut dyn ServerHost, mob: MobRef, brain: &mut Brain) {
    if brain.mining {
        let _ = mob.stop_breaking_block(host);
        brain.mining = false;
    }
}
fn release(host: &mut dyn ServerHost, e: EntityRef, brain: &mut Brain) {
    if let Some(mob) = host.mob(e) {
        stop_mining(host, mob, brain);
        if brain.target.is_some() || brain.ranged {
            let _ = mob.stop(host);
            let _ = mob.set_target(host, None);
        }
    }
    brain.target = None;
    brain.ranged = false;
    brain.ranged_weapon = None;
    brain.guard_until = 0;
    brain.shot.drawn_until = None;
}

fn wall_candidate(host: &dyn ServerHost, level: LevelRef, pos: [f64; 3], to: [f64; 3]) -> Option<[i32;3]> {
    let [dx,dz] = rules::horizontal_dir(pos,to)?;
    let feet = pos.map(|v| v.floor() as i32);
    for offset in [0.8, 1.2, 1.7] {
        let x = (pos[0]+dx*offset).floor() as i32;
        let z = (pos[2]+dz*offset).floor() as i32;
        if [x,z] == [feet[0],feet[2]] { continue; }
        let lo = [x,feet[1],z];
        let hi = [x,feet[1]+1,z];
        if !level.is_loaded(host,lo) || !level.is_loaded(host,hi) { continue; }
        // An isolated step is handled by vanilla pathing, not destroyed.
        if !block_collides(host,level,hi) { continue; }
        for at in [lo,hi] {
            if !is_true_wall(host,level,at) { continue; }
            // Preserve block entities (including storage and the medicine table).
            if host.block_entity(level,at).is_some() { continue; }
            return Some(at);
        }
    }
    None
}

fn try_breach(host: &mut dyn ServerHost, level: LevelRef, mob: MobRef, pos: [f64;3], target: Target, brain: &mut Brain) -> bool {
    let Some(at) = wall_candidate(host,level,pos,target.pos) else { stop_mining(host,mob,brain); return false };
    // Native job obeys mobGriefing, protection hooks, hardness, tool speed,
    // crack progression and normal block destruction effects.
    let active = mob.break_block(host,at,false);
    if active { brain.mining = true; let _ = mob.stop(host); }
    else { stop_mining(host,mob,brain); }
    active
}

fn try_jump(host: &mut dyn ServerHost, level: LevelRef, e: EntityRef, pos: [f64;3], to: [f64;3], brain: &mut Brain, now: u64) -> bool {
    if now < brain.next_jump || e.on_ground(host) != Some(true) { return false; }
    let distance = (to[0]-pos[0]).hypot(to[2]-pos[2]);
    if !(0.6..=4.5).contains(&distance) { return false; }
    let Some([dx,dz]) = rules::horizontal_dir(pos,to) else { return false };
    let foot = pos.map(|v|v.floor() as i32);
    let ahead = [(pos[0]+dx*1.0).floor() as i32,foot[1],(pos[2]+dz*1.0).floor() as i32];
    if [ahead[0],ahead[2]] == [foot[0],foot[2]] { return false; }
    let high = [ahead[0],ahead[1]+1,ahead[2]];
    let top = [ahead[0],ahead[1]+2,ahead[2]];
    let head = [ahead[0],ahead[1]+3,ahead[2]];
    let overhead = [foot[0],foot[1]+2,foot[2]];
    let overhead2 = [foot[0],foot[1]+3,foot[2]];
    if [ahead,high,top,head,overhead,overhead2].iter().any(|p|!level.is_loaded(host,*p)) { return false; }
    if !block_collides(host,level,ahead) || !block_collides(host,level,high)
        || [top,head,overhead,overhead2].iter().any(|p|block_collides(host,level,*p)) { return false; }
    brain.next_jump = now.saturating_add(28);
    let _ = e.set_velocity(host,[dx*0.30,0.69,dz*0.30]);
    true
}

fn try_pillar(host: &mut dyn ServerHost, level: LevelRef, e: EntityRef, pos: [f64;3], to: [f64;3], brain: &mut Brain, now: u64) -> bool {
    if now < brain.next_place || e.on_ground(host) != Some(true) || to[1]-pos[1]<2.0
        || (to[0]-pos[0]).hypot(to[2]-pos[2])>2.5 || !mob_griefing(host,level) { return false; }
    let foot = pos.map(|v|v.floor() as i32);
    let below = [foot[0],foot[1]-1,foot[2]];
    let up = [foot[0],foot[1]+1,foot[2]];
    let upper = [foot[0],foot[1]+2,foot[2]];
    if [foot,below,up,upper].iter().any(|p|!level.is_loaded(host,*p)) { return false; }
    if !matches!(block_id(host,level,foot).as_deref(),Some("minecraft:air"|"minecraft:cave_air"))
        || !block_collides(host,level,below) || block_collides(host,level,up) || block_collides(host,level,upper) { return false; }
    // Do not place into a different living actor's body.
    if level.entities_in(host,[foot[0] as f64,foot[1] as f64,foot[2] as f64],
        [foot[0] as f64+1.,foot[1] as f64+1.,foot[2] as f64+1.])
        .unwrap_or_default().into_iter().any(|other| other.id()!=e.id() && host.living(other).is_some()) { return false; }
    let Some(cobble) = host.block_state_id("minecraft:cobblestone") else { return false };
    let new_pos = [pos[0],(foot[1]+1) as f64,pos[2]];
    // Move first; if teleport fails, never place a block inside the zombie.
    if !e.teleport_to(host,new_pos,None) { return false; }
    if level.set_block(host,foot,cobble,BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS).is_err() {
        let _ = e.teleport_to(host,pos,None);
        return false;
    }
    brain.next_place = now.saturating_add(60);
    true
}

fn shoot(host: &mut dyn ServerHost, e: EntityRef, living: LivingRef, target: Target, crossbow: bool) -> bool {
    let Some(eye) = e.eye_position(host) else { return false };
    let aim = [target.eye[0]-eye[0],target.eye[1]-eye[1]+0.12,target.eye[2]-eye[2]];
    let horizontal = aim[0].hypot(aim[2]);
    if !horizontal.is_finite() || horizontal<0.05 || !aim[1].is_finite() { return false; }
    let yaw = (-aim[0].atan2(aim[2])).to_degrees() as f32;
    let pitch = (-aim[1].atan2(horizontal)).to_degrees() as f32;
    if !e.set_rotation(host,yaw,pitch) { return false; }
    let Some(ammo) = item_stack(host,"minecraft:arrow") else { return false };
    let Ok(kind) = Identifier::parse("minecraft:arrow") else { return false };
    let Some(arrow) = host.spawn_projectile_from_rotation(living,&kind,&ammo,0.,
        if crossbow { 2.0 } else { 1.6 },if crossbow { 4. } else { 6. }) else { return false };
    if !arrow.set_base_damage(host,if crossbow { 2.5 } else { 2.0 })
        || !arrow.set_pickup(host,ArrowPickup::Disallowed) {
        let _ = arrow.entity().discard(host);
        return false;
    }
    let _ = e.play_sound(host,if crossbow { "minecraft:item.crossbow.shoot" } else { "minecraft:entity.skeleton.shoot" },0.85,1.0);
    true
}

fn ranged_kind(host: &dyn ServerHost, living: LivingRef, kind: &str) -> Option<bool> {
    if !vanilla_equipment_kind(kind) { return None; }
    match living.equipment(host,EquipmentSlot::MainHand)?.item().id(host).as_str() {
        "minecraft:bow" => Some(false),
        "minecraft:crossbow" => Some(true),
        _ => None,
    }
}

struct WorkBudget { nav: usize, shots: usize }
fn drive(host: &mut dyn ServerHost, level: LevelRef, e: EntityRef, living: LivingRef, kind: &str,
         stage: i32, horde: bool, targets: &[Target], brain: &mut Brain, now: u64, budget: &mut WorkBudget) {
    let Some(pos) = e.position(host) else { return };
    let Some(mob) = host.mob(e) else { return };
    brain.track_progress(now,pos);
    equip_once(host,e,living,kind,stage,brain);
    let eye = e.eye_position(host).unwrap_or([pos[0],pos[1]+1.5,pos[2]]);
    let Some((target,seen,distance)) = choose_target(host,level,pos,eye,targets,brain,stage,horde,now) else {
        release(host,e,brain);return
    };
    let Some(target_living) = host.living(target.player.entity()) else { release(host,e,brain);return };
    let switched = brain.target != Some(target.uuid);
    if switched {
        stop_mining(host,mob,brain);
        brain.stalled = 0;
        brain.shot.drawn_until = None;
        brain.guard_until = 0;
        brain.target = Some(target.uuid);
        brain.next_nav = 0;
        brain.next_target = 0;
    }
    if seen || switched || horde || target.noise_range > 0. && distance <= target.noise_range.powi(2) { brain.last_seen = now; }

    if let Some(crossbow) = ranged_kind(host,living,kind) {
        if seen && (3.5*3.5..=16.*16.).contains(&distance) {
            stop_mining(host,mob,brain);
            brain.guard_until = 0;
            brain.ranged = true;
            if brain.ranged_weapon != Some(crossbow) {
                brain.shot.drawn_until = None;
                brain.ranged_weapon = Some(crossbow);
            }
            // Humanoid zombies don't have a native ranged goal. Suppress their
            // ordinary melee target only during our actual ranged stance.
            let _ = mob.set_target(host,None);
            let _ = mob.stop(host);
            let _ = mob.look_at(host,target.eye);
            match brain.shot.step(now,true,crossbow) {
                ShotAction::Draw if crossbow => {
                    let _ = e.play_sound(host,"minecraft:item.crossbow.loading_start",0.7,1.);
                }
                ShotAction::Fire if budget.shots>0 => {
                    budget.shots-=1;
                    // Final line-of-sight recheck before an actual native launch.
                    let ok = visible(host,level,eye,target) && shoot(host,e,living,target,crossbow);
                    brain.shot.fired(now,crossbow,ok);
                }
                _ => {}
            }
            return;
        }
    }
    if brain.ranged {
        brain.ranged=false;
        brain.ranged_weapon=None;
        brain.shot.drawn_until=None;
        brain.next_target=0;
    }
    brain.shot.drawn_until=None;
    let shield = vanilla_equipment_kind(kind) && living.equipment(host,EquipmentSlot::OffHand)
        .is_some_and(|s|s.item().id(host)=="minecraft:shield")
        && living.used_item_hand(host).is_none();
    if !shield || !seen || distance>25. { brain.guard_until=0; }
    else if now>=brain.next_guard {
        brain.guard_until=now.saturating_add(12);
        brain.next_guard=now.saturating_add(SHIELD_RECOVERY);
    }
    // Limit host target writes. Never reset the native path every tick.
    if switched || now>=brain.next_target {
        let _ = mob.set_target(host,Some(target_living));
        brain.next_target=now.saturating_add(18);
    }
    // Try the native path first, then a high jump / pillar / protected mining job.
    // A moving or visible target never triggers gratuitous block destruction.
    if brain.stalled>=rules::breach_wait(stage) || brain.mining {
        if stage>=7 && !seen && distance<=100. && try_jump(host,level,e,pos,target.pos,brain,now) {
            stop_mining(host,mob,brain); brain.stalled=0; return;
        }
        if rules::can_place_blocks(stage) && try_pillar(host,level,e,pos,target.pos,brain,now) {
            stop_mining(host,mob,brain); brain.stalled=0; return;
        }
        if stage>=4 && !seen && distance<=100. && mob_griefing(host,level)
            && try_breach(host,level,mob,pos,target,brain) { return; }
    }
    stop_mining(host,mob,brain);
    if (!seen || horde && distance>rules::follow_range(stage).powi(2))
        && distance>4. && now>=brain.next_nav && budget.nav>0 {
        // Distant horde members path toward a bounded intermediate waypoint.
        let mut destination=target.pos;
        if distance>20.*20. {
            if let Some([dx,dz])=rules::horizontal_dir(pos,target.pos) {
                destination=[pos[0]+dx*16.,pos[1],pos[2]+dz*16.];
            }
        }
        if level.is_loaded(host,destination.map(|v|v.floor() as i32)) {
            budget.nav-=1;
            let _=mob.move_to(host,destination,1.0);
        }
        brain.next_nav=now.saturating_add(16);
    }
}

// Damage callbacks are not world-mutable. Debit the guard window immediately,
// then play feedback and wear the actual shield on the next server tick.
pub(crate) fn incoming(event: &mut LivingIncomingDamageEvent<'_>, now: u64) {
    if !vanilla_equipment_kind(event.kind) || event.cancelled
        || !event.container.new_damage().is_finite() || event.container.new_damage()<=0.
        || event.source.causing<=0 || event.source.causing==event.entity
        || !matches!(event.source.damage_type,"minecraft:player_attack"|"minecraft:player_attack_sweep"|
            "minecraft:mob_attack"|"minecraft:mob_attack_no_aggro"|"minecraft:arrow"|"minecraft:trident")
        || !rules::frontal(event.victim.position,event.victim.view,event.source.position) { return; }
    let Ok(id)=u32::try_from(event.entity) else { return };
    let mut rt=RUNTIME.lock().unwrap();
    if rt.pending_guards.len()>=64 { return; }
    let Some(b)=rt.brains.get_mut(&id) else { return };
    if b.guard_until==0 || now>b.guard_until || now.saturating_sub(b.last_update)>12 { return; }
    if event.container.scale_original(0.40).is_err() { return; }
    let uuid=b.uuid;
    b.guard_until=0;
    b.next_guard=now.saturating_add(SHIELD_RECOVERY);
    rt.pending_guards.push((id,uuid));
}
fn guard_feedback(host: &mut dyn ServerHost) {
    let pending=std::mem::take(&mut RUNTIME.lock().unwrap().pending_guards);
    for (id,uuid) in pending {
        let Some(e)=host.entity(id) else { continue };
        if e.uuid(host)!=Some(uuid) || e.is_alive(host)!=Some(true) { continue; }
        let (Some(l),Some(level))=(host.living(e),e.level(host)) else { continue };
        let Some(shield)=l.equipment(host,EquipmentSlot::OffHand) else { continue };
        if shield.item().id(host)!="minecraft:shield" { continue; }
        let _=e.play_sound(host,"minecraft:item.shield.block",1.,1.);
        if let Ok(next)=shield.hurt_and_break(host,level,1,None) {
            let _=l.set_equipment(host,EquipmentSlot::OffHand,next);
        }
    }
}

fn refresh_queue(host: &mut dyn ServerHost, targets: &[Target],now:u64) {
    let (horde_ids,event_id)={
        let rt=RUNTIME.lock().unwrap();
        if rt.horde.active { (rt.horde.ids.clone(),rt.horde.event_id) } else { (Vec::new(),0) }
    };
    let tag=(event_id!=0).then(||horde_tag(event_id));
    let mut rebound=Vec::new();
    let sample_projectiles=now%10==0;
    let old_projectiles=if sample_projectiles {RUNTIME.lock().unwrap().seen_projectiles.clone()} else {HashSet::new()};
    let mut projectiles=HashSet::new();
    let mut loud_players=HashSet::new();
    let mut seen=HashSet::new();
    let mut order=Vec::new();
    for id in horde_ids {
        if seen.insert(id) { order.push(id); }
    }
    for p in targets {
        let [x,y,z]=p.pos;
        // Preserve the existing scan budget except during a heavy equipment shot.
        let r=40_f64.max(p.noise_range);
        let entities=p.level.entities_in(host,[x-r,y-24.,z-r],[x+r,y+24.,z+r]).unwrap_or_default();
        for e in entities {
            if seen.contains(&e.id()) { continue; }
            let Some(kind)=entity_kind(host,e) else{continue};
            if sample_projectiles && matches!(kind.as_str(),"minecraft:arrow"|"minecraft:spectral_arrow"|"minecraft:trident") {
                if projectiles.insert(e.id()) && !old_projectiles.contains(&e.id())
                    && !e.tags(host).is_some_and(|tags|tags.iter().any(|tag|tag==crate::weapons::PROJECTILE_TAG)) {
                    if let Some(owner)=host.projectile(e).and_then(|p|p.owner(host)){
                        if let Some(shooter)=targets.iter().find(|p|p.player.entity().id()==owner.id()){
                            loud_players.insert(shooter.uuid);
                        }
                    }
                }
                continue;
            }
            if is_infector(&kind) && e.is_alive(host)==Some(true) {
                seen.insert(e.id()); order.push(e.id());
                if tag.as_ref().is_some_and(|tag|e.tags(host).is_some_and(|tags|tags.iter().any(|t|t==tag))){
                    if let Some(uuid)=e.uuid(host){rebound.push((e.id(),uuid));}
                }
            }
        }
    }
    // Survivors' nearby zombies plus the already loaded event participants.
    let mut rt=RUNTIME.lock().unwrap();
    if rt.horde.active && rt.horde.event_id==event_id {
        let cap=crate::save_rules::issue_cap(rt.horde.target) as usize;
        for (id,uuid) in rebound {
            if rt.horde.member_uuids.len()>=cap{break}
            if rt.horde.member_uuids.insert(id,uuid).is_none(){rt.horde.ids.push(id);}
        }
    }
    if sample_projectiles {
        rt.seen_projectiles=projectiles;
        for uuid in loud_players {
            rt.weapon_noise_until.entry(uuid).or_default().record(now,crate::weapon_rules::Band::Normal,40);
        }
    }
    rt.zombie_ids=seen;
    // Keep existing queue order so dense hordes do not starve later IDs.
    let mut queue=std::mem::take(&mut rt.ai_pending);
    rules::refresh_pending(&mut queue,&rt.zombie_ids,order,rules::AI_QUEUE_CAP);
    rt.ai_pending=queue;
}

pub(crate) fn idle(host: &mut dyn ServerHost) {
    let old={
        let mut rt=RUNTIME.lock().unwrap();
        rt.ai_pending.clear();rt.zombie_ids.clear();rt.noise_until.clear();
        rt.seen_projectiles.clear();rt.weapon_noise_until.clear();
        rt.pending_guards.clear();
        std::mem::take(&mut rt.brains)
    };
    for (id,mut b) in old {
        if let Some(e)=host.entity(id) {
            if e.uuid(host)==Some(b.uuid) { release(host,e,&mut b); }
        }
    }
}

pub(crate) fn tick(host: &mut dyn ServerHost, all: &[PlayerRef], now: u64) {
    guard_feedback(host);
    let targets=players(host,all,now);
    if targets.is_empty() { idle(host);return; }
    if now%rules::AI_SCAN_INTERVAL==0 || now==1 { refresh_queue(host,&targets,now); }
    let (batch,horde): (Vec<u32>,HashMap<u32,u128>)={
        let mut rt=RUNTIME.lock().unwrap();
        let n=rt.ai_pending.len().min(rules::AI_BUDGET);
        let batch=rt.ai_pending.drain(..n).collect();
        let horde=if rt.horde.active {rt.horde.member_uuids.clone()} else {HashMap::new()};
        (batch,horde)
    };
    let mut budget=WorkBudget{nav:rules::NAV_BUDGET,shots:rules::SHOT_BUDGET};
    // Share the day and moon calculation across every processed mob in a level.
    let mut worlds:Vec<(LevelRef,i32,bool,Option<Moon>,i64)>=Vec::new();
    for id in batch {
        let Some(e)=host.entity(id) else { continue };
        if e.is_alive(host)!=Some(true) { continue; }
        let Some(kind)=entity_kind(host,e).filter(|k|is_infector(k)) else { continue };
        let (Some(pos),Some(level),Some(living),Some(uuid))=(e.position(host),e.level(host),host.living(e),e.uuid(host)) else { continue };
        let (stage,moon_night,moon,day_time)=if let Some(&(_,stage,night,moon,time))=worlds.iter().find(|entry|entry.0==level){
            (stage,night,moon,time)
        }else{
            let Some(time)=level.day_time(host) else{continue};
            let stage=stage_for_day(day_from_time(time));
            let moon=moon_for_day(level.seed(host).unwrap_or(0),day_from_time(time));
            let night=is_night(time)&&moon.is_some();
            worlds.push((level,stage,night,moon,time));(stage,night,moon,time)
        };
        update_zombie_attrs(host,e,living,&kind,stage,moon_night,moon);
        suppress_daylight_fire(host,e,level,day_time);
        if kind=="zombie_apocalypse:zombie_worms" {
            ZombieApocalypse.update_worm(host,e,pos,all,level,now);
            continue;
        }
        let old=RUNTIME.lock().unwrap().brains.remove(&id);
        let mut brain=old.filter(|b|b.uuid==uuid).unwrap_or_else(||Brain::new(uuid,now,pos));
        drive(host,level,e,living,&kind,stage,horde.get(&id)==Some(&uuid),&targets,&mut brain,now,&mut budget);
        RUNTIME.lock().unwrap().brains.insert(id,brain);
    }
    if now%20==0 {
        let stale={
            let mut rt=RUNTIME.lock().unwrap();
            let ids:Vec<_>=rt.brains.iter().filter(|(_,b)|now.saturating_sub(b.last_update)>35).map(|(&id,_)|id).collect();
            ids.into_iter().filter_map(|id|rt.brains.remove(&id).map(|b|(id,b))).collect::<Vec<_>>()
        };
        for (id,mut b) in stale {
            if let Some(e)=host.entity(id) {
                if e.uuid(host)==Some(b.uuid) { release(host,e,&mut b); }
            }
        }
    }
    if now%200==0 {
        let ids:Vec<_>={
            let rt=RUNTIME.lock().unwrap();
            rt.zombies.keys().chain(rt.worms.keys()).chain(rt.creeper_adjusted.keys()).copied().collect()
        };
        let expired:HashSet<_>=ids.into_iter().filter(|id|!host.entity(*id).is_some_and(|e|e.is_alive(host)==Some(true))).collect();
        let mut rt=RUNTIME.lock().unwrap();
        rt.zombies.retain(|id,_|!expired.contains(id));rt.worms.retain(|id,_|!expired.contains(id));
        rt.creeper_adjusted.retain(|id,_|!expired.contains(id));
        rt.noise_until.retain(|_,t|*t>=now);
    }
}

pub(crate) fn suppress_daylight_fire(host: &mut dyn ServerHost, e: EntityRef, level: LevelRef, day_time: i64) {
    if tick_of_day(day_time)>=12000 || e.fire_ticks(host).unwrap_or(0)<=0
        || e.is_in_lava(host)!=Some(false)
        || level.dimension().id(host).as_deref()!=Some("minecraft:overworld") { return; }
    let Some(at)=e.block_position(host) else { return };
    if level.can_see_sky(host,at)!=Some(true) { return; }
    for p in [at,[at[0],at[1]-1,at[2]],[at[0],at[1]+1,at[2]]] {
        if matches!(block_id(host,level,p).as_deref(),Some("minecraft:fire"|"minecraft:soul_fire"|
            "minecraft:lava"|"minecraft:campfire"|"minecraft:soul_campfire"|"minecraft:magma_block")) { return; }
    }
    // The pinned API cannot distinguish the ignition cause; suppress only
    // daylight exposure, leaving lava and obvious environmental fires intact.
    let _=e.extinguish_fire(host);
}
