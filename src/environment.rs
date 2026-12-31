//! Client-only atmosphere; no new textures, particle emitters or entity searches.
use super::*;
use crate::atmosphere_rules::{self as rules, MoonTint};
use mod_api::client::fog::{FogData, FogType};

const MAX_HUD_AGE: u64 = 80;
static CLIENT_TICK: AtomicU64 = AtomicU64::new(0);
static HORDE_FADE: Mutex<f32> = Mutex::new(0.);

pub(super) struct HudSnapshot {
    pub value: HudState,
    received_at: u64,
}

pub(super) fn receive(value: HudState) {
    let now=CLIENT_TICK.load(Ordering::Relaxed);
    *HUD.lock().unwrap()=Some(HudSnapshot { value, received_at: now });
}

pub(super) fn reset() {
    *HUD.lock().unwrap()=None;
    *HORDE_FADE.lock().unwrap()=0.;
}

fn local_day_time(host: &dyn ClientHost) -> Option<i64> {
    let level=host.client_session().client_level()?;
    if host.level("minecraft:overworld") != Some(level) { return None; }
    level.day_time(host)
}

fn fresh(snapshot: &HudSnapshot) -> bool {
    CLIENT_TICK.load(Ordering::Relaxed).saturating_sub(snapshot.received_at)<=MAX_HUD_AGE
}

pub(super) fn tick(host: &dyn ClientHost) {
    CLIENT_TICK.fetch_add(1, Ordering::Relaxed);
    if host.client_session().client_level().is_none() {
        // Leaving a world discards the previous world's event state.
        reset();
        return;
    }
    if local_day_time(host).is_none() {
        *HORDE_FADE.lock().unwrap()=0.;
        return;
    }
    let horde=HUD.lock().unwrap().as_ref().filter(|s| fresh(s) && s.value.active).map(|s| s.value.horde_active);
    let mut fade=HORDE_FADE.lock().unwrap();
    *fade=match horde {
        Some(active) => rules::horde_step(*fade, active),
        None => 0.,
    };
}

pub(super) fn hud(host: &dyn ClientHost) -> Option<HudState> {
    host.client_session().client_level()?;
    let time=local_day_time(host);
    let current=HUD.lock().unwrap();
    let snapshot=current.as_ref().filter(|s| fresh(s))?;
    // Outside the overworld keep medical risk/countdown, but not overworld events.
    if snapshot.value.active {
        if time.is_none_or(|t|day_from_time(t)!=i64::from(snapshot.value.day)) { return None; }
    } else if time.is_some() || snapshot.value.infected_secs==0 {
        return None;
    }
    Some(snapshot.value.clone())
}

pub(super) fn moon_hud_color(name: &str) -> u32 {
    MoonTint::from_name(name).map(MoonTint::hud).unwrap_or(0xFFFF_FFFF)
}

fn current(host: &dyn ClientHost, fog: bool, moonlight: bool) -> Option<rules::FogProfile> {
    let time=local_day_time(host)?;
    let day=day_from_time(time);
    let moon={
        let current=HUD.lock().unwrap();
        let snapshot=current.as_ref().filter(|s| fresh(s) && s.value.active)?;
        // Across sunrise (before the next packet) retain natural fog but never show
        // yesterday's special moon. Derive stage from local time to prevent a flash.
        if moonlight && i64::from(snapshot.value.day)==day {
            MoonTint::from_name(&snapshot.value.moon_name)
        } else { None }
    };
    let horde=*HORDE_FADE.lock().unwrap();
    Some(rules::profile(stage_for_day(day),time,moon,horde,fog))
}

fn apply_fog(fog: &mut FogData, p: rules::FogProfile, distance_enabled: bool) {
    if p.opacity>0. {
        let rgb=rules::blend([fog.color[0],fog.color[1],fog.color[2]],p.color,p.opacity);
        // Do not overwrite alpha or propagate invalid color values.
        if rgb.iter().all(|c| c.is_finite()) {
            fog.color[..3].copy_from_slice(&rgb.map(|c|c.clamp(0.,1.)));
        }
    }
    if distance_enabled {
        // Do not extend shorter vanilla fog effects or touch terrain render distance.
        let far=fog.environmental_end.min(p.distance);
        if fog.environmental_end.is_finite() && far>0. && far<fog.environmental_end {
            fog.environmental_start=fog.environmental_start.min(far*0.26);
            fog.environmental_end=far;
            fog.sky_end=fog.sky_end.min(far*1.6);
            fog.cloud_end=fog.cloud_end.min(far*2.1);
        }
    }
}

pub(super) fn render_fog(host: &dyn ClientHost, event: &mut mod_api::RenderFogEvent<'_>) {
    // Leave underwater/lava/powder snow fog to the engine.
    if event.fog_type!=FogType::Atmospheric { return; }
    let fog=host.setting_bool("apocalypse_fog").unwrap_or(true);
    let moonlight=host.setting_bool("colored_moonlight").unwrap_or(true);
    if !fog && !moonlight { return; }
    if let Some(p)=current(host,fog,moonlight) {
        apply_fog(event.fog,p,fog);
    }
}

pub(super) fn sky(host: &dyn ClientHost, event: &mut mod_api::ComputeSkyColorEvent<'_>) {
    if !host.setting_bool("colored_moonlight").unwrap_or(true) { return; }
    if let Some((rgb,opacity))=current(host,false,true).and_then(|p|p.sky) {
        *event.rgb=rules::blend(*event.rgb,rgb,opacity);
    }
}
