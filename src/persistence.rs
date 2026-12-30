//! World-scoped progression and bounded pre-reservation of horde spawn credits.
use mod_api::*;
use crate::{RUNTIME,day_from_time,save_rules::{self as rules,SaveState}};

fn path()->Option<ConfigPath>{ConfigPath::new("apocalypse-events-v1.dat").ok()}

pub(super) fn load(host:&mut dyn ServerHost){
    if RUNTIME.lock().unwrap().event_save_loaded{return}
    let Some(day_time)=host.level("minecraft:overworld").and_then(|l|l.day_time(host)) else{return};
    let day=day_from_time(day_time).max(1);
    let raw=path().and_then(|p|host.world_data_files().read(&p).ok());
    let decoded=raw.as_deref().and_then(SaveState::decode);
    let fallback_day=day.saturating_add(8).max(45);
    let mut rt=RUNTIME.lock().unwrap();
    if rt.event_save_loaded{return}
    rt.event_save_loaded=true;
    if let Some(s)=decoded {
        rt.last_day_announce=s.last_day;
        rt.last_warn_night=s.last_warn;
        rt.last_moon_apply=s.last_moon;
        rt.last_day_horde_warn=s.last_horde_warn;
        rt.horde.next_day=s.next_day;
        rt.horde.active=s.active;
        rt.horde.warned=s.warned;
        rt.horde.timer=s.timer;
        rt.horde.event_id=s.event_id;
        rt.horde.target=s.target;
        rt.horde.spawn_pending=s.pending;
        rt.horde.spawned_total=s.issued;
        rt.horde.rebind=s.active;
        for (uuid,hits) in s.infection {
            if hits==rules::INFECTION_PENDING {rt.pending_infect.push(uuid);}
            else {rt.infection_hits.insert(uuid,u32::from(hits));}
        }
        rt.event_save_last=raw.unwrap_or_default();
    }else if raw.is_some() {
        // Never overwrite an unrecognized/corrupt checkpoint. Resume ordinary
        // play without immediately starting a duplicate horde on an old day.
        rt.event_save_blocked=true;
        rt.horde.next_day=fallback_day;
    }else if day>45 {
        // Upgrading an already-advanced world without a checkpoint should
        // not immediately replay the first horde at login.
        rt.horde.next_day=day.saturating_add(1);
    }
}

fn snapshot(clean:bool)->Option<Vec<u8>>{
    let rt=RUNTIME.lock().unwrap();
    if !rt.event_save_loaded || rt.event_save_blocked{return None}
    let h=&rt.horde;
    let mut infection:Vec<(u128,u8)>=rt.infection_hits.iter().filter_map(|(&id,&n)|
        (n>0 && n<u32::from(rules::INFECTION_PENDING)).then_some((id,n as u8))).collect();
    infection.extend(rt.pending_infect.iter().map(|&id|(id,rules::INFECTION_PENDING)));
    let (pending,issued)=rules::saved_budget(h.spawn_pending,h.reserved,h.spawned_total,clean);
    SaveState{
        last_day:rt.last_day_announce.max(0),last_warn:rt.last_warn_night.max(0),
        last_moon:rt.last_moon_apply.max(0),last_horde_warn:rt.last_day_horde_warn.max(0),
        next_day:h.next_day.max(1),active:h.active,warned:h.warned,
        timer:if h.active {h.timer} else {0},event_id:if h.active {h.event_id} else {0},
        target:if h.active {h.target} else {0},pending:if h.active {pending} else {0},
        issued:if h.active {issued} else {0},infection,
    }.encode()
}

fn warn_once(host:&mut dyn ServerHost,corrupt:bool){
    let players=host.players().server_players();
    if players.is_empty(){return}
    {
        let mut rt=RUNTIME.lock().unwrap();
        if rt.event_save_warned{return}
        rt.event_save_warned=true;
    }
    for p in players {
        let lang=crate::player_lang(p.uuid());
        let text=match (corrupt,lang.as_str()){
            (true,"zh")=>"惊变进度存档损坏或版本不兼容：旧文件已保留，本局进度暂不保存。",
            (false,"zh")=>"惊变进度暂时无法写入存档，重新进入世界可能丢失部分事件进度。",
            (true,"th")=>"ไฟล์ความคืบหน้าไม่รองรับหรือเสียหาย เก็บไฟล์เดิมไว้โดยไม่เขียนทับ",
            (false,"th")=>"บันทึกความคืบหน้าไม่ได้ อาจสูญเสียบางส่วนเมื่อเปิดโลกใหม่",
            (true,_)=>"Apocalypse checkpoint is invalid or unsupported. The existing file was preserved.",
            (false,_)=>"Apocalypse checkpoint could not be written; event progress may be lost on reload.",
        };
        let _=p.tell(host,Text::literal(text));
    }
}

pub(super) fn checkpoint(host:&mut dyn ServerHost,clean:bool)->bool{
    let Some(bytes)=snapshot(clean) else {
        let (loaded,blocked)={let rt=RUNTIME.lock().unwrap();(rt.event_save_loaded,rt.event_save_blocked)};
        if loaded {warn_once(host,blocked);}
        return false
    };
    if RUNTIME.lock().unwrap().event_save_last==bytes{return true}
    let ok=path().is_some_and(|p|host.world_data_files().write(&p,&bytes).is_ok());
    if ok{
        let mut rt=RUNTIME.lock().unwrap();
        rt.event_save_last=bytes;
    }else{warn_once(host,false);}
    ok
}
