//! Shared, bounded native summon scheduler. No additional entity scans or
//! artificially loaded chunks. Work is dropped conservatively on world exit.
use mod_api::*;
use horizon_core::nbt::Compound;
use std::collections::{HashMap,VecDeque};
use crate::{RUNTIME,day_from_time,stage_for_day,rand_f64,rand_u32,clone_rolls,safe_spawn_at,
    update_zombie_attrs,moon_for_day,is_night,same_dimension,survival_target,spawn_rules as rules};
use rules::Kind;

struct Request{dim:String,center:[f64;3],expires:u64}
struct Task{
    dim:String,center:[f64;3],kind:Kind,strong:bool,target:Option<u128>,
    radius:f64,expires:u64,
}
#[derive(Default)]
pub(super) struct SpawnWork {
    requests:VecDeque<Request>,
    natural:VecDeque<Task>,
    outbreak:VecDeque<Task>,
    last_burst:HashMap<u128,u64>,
}

pub(super) fn enqueue_clone(dim:&str,center:[f64;3],now:u64){
    if !center.iter().all(|v|v.is_finite()){return}
    let mut rt=RUNTIME.lock().unwrap();
    if rt.spawn_work.requests.len()<rules::REQUEST_CAP{
        rt.spawn_work.requests.push_back(Request{dim:dim.to_owned(),center,expires:now.saturating_add(rules::REQUEST_LIFETIME)});
    }
}
pub(super) fn enqueue_outbreak(dim:&str,center:[f64;3],day:i64,player:u128,now:u64)->Option<usize>{
    if !center.iter().all(|v|v.is_finite()){return None}
    let mut rt=RUNTIME.lock().unwrap();
    let work=&mut rt.spawn_work;
    work.last_burst.retain(|_,tick|!rules::can_issue_outbreak(now,Some(*tick)));
    if !rules::can_issue_outbreak(now,work.last_burst.get(&player).copied()){return None}
    // Guard a native effect-removal callback that may briefly report the same
    // expired effect again. Never issue the same player's batch twice.
    work.last_burst.insert(player,now);
    let q=&mut work.outbreak;
    q.retain(|t|t.expires>=now);
    let n=rules::OUTBREAK_CAP.saturating_sub(q.len()).min(25);
    for kind in rules::outbreak_kinds().into_iter().take(n){
        q.push_back(Task{dim:dim.to_owned(),center,kind,strong:day>=41,target:Some(player),
            radius:5.,expires:now.saturating_add(rules::OUTBREAK_LIFETIME)});
    }
    Some(n)
}
fn expand_requests(host:&dyn ServerHost,now:u64){
    let requests:Vec<Request>={
        let mut rt=RUNTIME.lock().unwrap();
        let work=&mut rt.spawn_work;
        work.requests.retain(|r|r.expires>=now);
        work.natural.retain(|t|t.expires>=now);
        if work.natural.len()>=rules::NATURAL_CAP{return}
        let n=work.requests.len().min(rules::REQUEST_BUDGET);
        work.requests.drain(..n).collect()
    };
    if requests.is_empty(){return}
    let mut tasks=Vec::new();
    for req in requests {
        let Some(level)=host.level(&req.dim) else{continue};
        if !level.is_loaded(host,req.center.map(|v|v.floor() as i32)){continue}
        let Some(time)=level.day_time(host) else{continue};
        let stage=stage_for_day(day_from_time(time));
        for _ in 0..clone_rolls(stage){
            if rand_f64()<0.15{
                tasks.push(Task{dim:req.dim.clone(),center:req.center,kind:Kind::Zombie,strong:false,target:None,
                    radius:1.,expires:now.saturating_add(rules::NATURAL_LIFETIME)});
            }
            if rand_u32()%3==0{
                tasks.push(Task{dim:req.dim.clone(),center:req.center,kind:Kind::Worm,strong:stage>=5,target:None,
                    radius:1.,expires:now.saturating_add(rules::NATURAL_LIFETIME)});
            }
        }
    }
    let mut rt=RUNTIME.lock().unwrap();
    let q=&mut rt.spawn_work.natural;
    let room=rules::NATURAL_CAP.saturating_sub(q.len());
    q.extend(tasks.into_iter().take(room));
}

fn execute(host:&mut dyn ServerHost,task:Task){
    let Some(level)=host.level(&task.dim) else{return};
    if !level.is_loaded(host,task.center.map(|v|v.floor() as i32)){return}
    let dx=(rand_f64()*2.-1.)*task.radius;
    let dz=(rand_f64()*2.-1.)*task.radius;
    let point=[task.center[0]+dx,task.center[1],task.center[2]+dz];
    // Do not create an outbreak member directly in the afflicted player's cell.
    if task.target.is_some() && dx.hypot(dz)<1.{return}
    let Some(at)=safe_spawn_at(host,level,point) else{return};
    let kind=task.kind.id();
    let tag=task.kind.boost_tag(task.strong);
    let mut nbt=Compound::new();
    if let Some(tag)=tag{nbt.insert("Tags".into(),Tag::List(vec![Tag::String(tag.into())]));}
    let Some(id)=host.summon(&task.dim,kind,at,nbt) else{return};
    let Some(e)=host.entity(id) else{return};
    if let Some(tag)=tag{let _=e.add_tag(host,tag);}
    if let Some(uuid)=task.target {
        if let Some(p)=host.player(uuid).filter(|p|same_dimension(p,host,&task.dim)&&survival_target(host,*p)) {
            if p.entity().position(host).is_some_and(|pos|crate::rules::dist2(pos,at)<=48.*48.) {
                if let (Some(mob),Some(living))=(host.mob(e),host.living(p.entity())) {
                    let _=mob.set_target(host,Some(living));
                }
            }
        }
    }
    if tag.is_some(){
        // Native Tags are authoritative across chunk reloads; do not retain a
        // stale numeric entity ID which could be reused by an unrelated mob.
        RUNTIME.lock().unwrap().zombies.remove(&id);
        if let (Some(living),Some(time))=(host.living(e),level.day_time(host)){
            let day=day_from_time(time);
            let moon=moon_for_day(level.seed(host).unwrap_or(0),day);
            update_zombie_attrs(host,e,living,kind,stage_for_day(day),is_night(time)&&moon.is_some(),moon);
        }
    }
}
pub(super) fn tick(host:&mut dyn ServerHost,now:u64){
    expand_requests(host,now);
    let tasks:Vec<Task>={
        let mut rt=RUNTIME.lock().unwrap();
        let work=&mut rt.spawn_work;
        work.outbreak.retain(|t|t.expires>=now);
        if now%200==0{work.last_burst.retain(|_,tick|!rules::can_issue_outbreak(now,Some(*tick)));}
        let (a,b)=rules::split(work.outbreak.len(),work.natural.len());
        let mut out:Vec<_>=work.outbreak.drain(..a).collect();
        out.extend(work.natural.drain(..b));
        out
    };
    for task in tasks{execute(host,task);}
}
