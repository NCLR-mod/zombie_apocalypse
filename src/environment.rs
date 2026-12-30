//! Client-only atmospheric rendering. No particles, entity scans, or server world mutations.
use super::*;
use mod_api::client::fog::{FogData,FogType};

#[derive(Clone,Copy,Debug)]
struct Atmosphere {
    distance: f32,
    color: [f32;3],
    tint: f32,
}

fn moon_color(name: &str) -> Option<[f32;3]> {
    Some(match name {
        "赤月" => [0.43,0.065,0.075],
        "黄月" => [0.48,0.37,0.12],
        "绿月" => [0.13,0.39,0.22],
        "蓝月" => [0.12,0.27,0.52],
        _ => return None,
    })
}

pub(super) fn moon_hud_color(name: &str) -> u32 {
    match name {
        "赤月" => 0xFFFF_6A6A,
        "黄月" => 0xFFFF_D46A,
        "绿月" => 0xFF80_E99B,
        "蓝月" => 0xFF82_BBFF,
        _ => 0xFFFF_FFFF,
    }
}

fn blend(a:[f32;3], b:[f32;3], t:f32)->[f32;3] {
    let t=t.clamp(0.0,1.0);
    std::array::from_fn(|i| (a[i]*(1.0-t)+b[i]*t).clamp(0.0,1.0))
}

fn atmosphere(stage:i32,tod:i64,moon:&str,horde:bool,moonlight:bool)->Atmosphere {
    // Smooth twilight over roughly fifty real seconds on each side of the night.
    let tod=tod.rem_euclid(24000) as f32;
    let night=((tod-12000.0)/1600.0).clamp(0.0,1.0)
        *((24000.0-tod)/1800.0).clamp(0.0,1.0);
    let pressure=(stage.clamp(1,10)-1) as f32/9.0;
    let mut distance=112.0-18.0*pressure-40.0*night;
    let mut color=blend([0.53,0.57,0.56],[0.13,0.16,0.19],night);
    let mut tint=0.38+0.17*night;
    if moonlight && !moon.is_empty() && night>0.0 {
        if let Some(m)=moon_color(moon) {
            color=blend(color,m,night*0.8);
            tint=(tint+night*0.25).min(0.85);
            if moon=="赤月" { distance-=night*15.0; }
        }
    }
    if horde {
        distance=distance.min(48.0);
        color=blend(color,[0.35,0.22,0.19],0.25);
    }
    Atmosphere{distance:distance.max(28.0),color,tint}
}

fn apply_fog(fog:&mut FogData,p:Atmosphere,enable_fog:bool) {
    let current=[fog.color[0],fog.color[1],fog.color[2]];
    let rgb=blend(current,p.color,p.tint);
    fog.color[..3].copy_from_slice(&rgb);
    if enable_fog {
        // Preserve shorter vanilla fog (blindness, low view distance etc.).
        let far=fog.environmental_end.min(p.distance);
        if far.is_finite() && far>0.0 {
            fog.environmental_start=fog.environmental_start.min(far*0.22);
            fog.environmental_end=far;
            fog.sky_end=fog.sky_end.min(far*1.5);
            fog.cloud_end=fog.cloud_end.min(far*2.0);
        }
    }
}

fn current(host:&dyn ClientHost)->Option<(HudState,i64)> {
    // Do not affect other dimensions or servers lacking this mod's state.
    let level=host.client_session().client_level()?;
    if host.level("minecraft:overworld")!=Some(level) { return None; }
    let hud=HUD.lock().unwrap().clone().filter(|h|h.active)?;
    let time=level.day_time(host)?;
    if day_from_time(time)!=i64::from(hud.day) { return None; }
    Some((hud,time))
}

pub(super) fn render_fog(host:&dyn ClientHost,event:&mut mod_api::RenderFogEvent<'_>) {
    if event.fog_type!=FogType::Atmospheric { return; }
    let fog=host.setting_bool("apocalypse_fog").unwrap_or(true);
    let moonlight=host.setting_bool("colored_moonlight").unwrap_or(true);
    if !fog && !moonlight { return; }
    let Some((hud,time))=current(host) else { return };
    let moon=if moonlight {hud.moon_name.as_str()} else {""};
    if !fog && (moon_color(moon).is_none() || !is_night(time)) { return; }
    let p=atmosphere(hud.stage,time,moon,hud.horde_active,moonlight);
    apply_fog(event.fog,p,fog);
}

pub(super) fn sky(host:&dyn ClientHost,event:&mut mod_api::ComputeSkyColorEvent<'_>) {
    if !host.setting_bool("colored_moonlight").unwrap_or(true) { return; }
    let Some((hud,time))=current(host) else { return };
    let Some(color)=moon_color(&hud.moon_name) else { return };
    let tod=tick_of_day(time) as f32;
    let opacity=((tod-12500.0)/1200.0).clamp(0.0,1.0)
        *((24000.0-tod)/1800.0).clamp(0.0,1.0)*0.64;
    *event.rgb=blend(*event.rgb,color,opacity);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn daytime_fog_is_lighter_than_night_and_horde() {
        let noon=atmosphere(1,6000,"",false,true);
        let night=atmosphere(1,18000,"",false,true);
        let late=atmosphere(10,18000,"赤月",true,true);
        assert!(noon.distance>night.distance && night.distance>late.distance);
        assert!(late.distance>=28.0);
    }
    #[test]
    fn moon_colors_are_distinct_and_settings_respected() {
        let names=["赤月","黄月","绿月","蓝月"];
        for (i,name) in names.iter().enumerate() {
            let a=atmosphere(5,18000,name,false,true);
            for other in &names[..i] { assert_ne!(a.color,atmosphere(5,18000,other,false,true).color); }
            assert_eq!(atmosphere(5,18000,name,false,false).color,atmosphere(5,18000,"",false,false).color);
            assert_eq!(atmosphere(5,6000,name,false,true).color,atmosphere(5,6000,"",false,true).color);
        }
    }
    #[test]
    fn fog_never_extends_short_vanilla_visibility() {
        let mut f=FogData{color:[0.1,0.2,0.3,1.0],environmental_start:0.0,environmental_end:7.0,
            render_distance_start:48.0,render_distance_end:64.0,sky_end:7.0,cloud_end:8.0};
        apply_fog(&mut f,atmosphere(1,6000,"",false,true),true);
        assert_eq!(f.environmental_end,7.0);
        assert_eq!(f.render_distance_end,64.0);
        assert_eq!(f.color[3],1.0);
        assert!(f.color.iter().all(|c|c.is_finite() && (0.0..=1.0).contains(c)));
    }
}
