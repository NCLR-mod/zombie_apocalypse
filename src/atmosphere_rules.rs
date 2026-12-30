//! Deterministic, renderer-independent environmental transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoonTint { Red, Yellow, Green, Blue }

impl MoonTint {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "赤月" => Self::Red,
            "黄月" => Self::Yellow,
            "绿月" => Self::Green,
            "蓝月" => Self::Blue,
            _ => return None,
        })
    }
    pub fn rgb(self) -> [f32; 3] {
        match self {
            Self::Red => [0.42, 0.085, 0.09],
            Self::Yellow => [0.47, 0.38, 0.15],
            Self::Green => [0.14, 0.37, 0.24],
            Self::Blue => [0.13, 0.25, 0.49],
        }
    }
    pub fn hud(self) -> u32 {
        match self {
            Self::Red => 0xFFFF_7777,
            Self::Yellow => 0xFFFF_D46A,
            Self::Green => 0xFF80_E99B,
            Self::Blue => 0xFF82_BBFF,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FogProfile {
    pub distance: f32,
    pub color: [f32; 3],
    pub opacity: f32,
    pub sky: Option<([f32; 3], f32)>,
}
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    let t = t.clamp(0., 1.);
    std::array::from_fn(|i| a[i] * (1. - t) + b[i] * t)
}
pub fn night_weight(tod: i64) -> f32 {
    let t = tod.rem_euclid(24000) as f32;
    smooth((t - 12000.) / 1600.) * smooth((24000. - t) / 2000.)
}
pub fn moon_weight(tod: i64) -> f32 {
    let t = tod.rem_euclid(24000) as f32;
    smooth((t - 12500.) / 1500.) * smooth((24000. - t) / 2000.)
}
pub fn horde_step(previous: f32, active: bool) -> f32 {
    // 4 seconds to roll in or out, independent of render frame rate.
    let target = if active { 1. } else { 0. };
    (previous + (target - previous).clamp(-0.0125, 0.0125)).clamp(0., 1.)
}
pub fn profile(stage: i32, tod: i64, moon: Option<MoonTint>, horde: f32, fog_enabled: bool) -> FogProfile {
    let night = night_weight(tod);
    let hunger = ((stage.clamp(1, 10) - 1) as f32) / 9.;
    let storm = smooth(horde);
    let mut color = blend([0.53, 0.57, 0.56], [0.16, 0.19, 0.21], night);
    let mut distance = 124. - 24. * hunger - 36. * night;
    let mut opacity = if fog_enabled { 0.24 + 0.20 * night } else { 0. };
    let mut sky = None;
    if let Some(m) = moon {
        let amount = moon_weight(tod);
        if amount > 0. {
            let rgb = m.rgb();
            // When only colored moonlight is enabled, preserve daytime vanilla fog.
            if fog_enabled { color = blend(color, rgb, amount * 0.78); }
            else { color = rgb; }
            opacity += amount * 0.26;
            if m == MoonTint::Red { distance -= 12. * amount; }
            sky = Some((rgb, amount * 0.60));
        }
    }
    if fog_enabled {
        distance = distance * (1. - 0.26 * storm) - 10. * storm;
        color = blend(color, [0.37, 0.31, 0.28], storm * 0.38);
        opacity += 0.16 * storm;
    }
    FogProfile { distance: distance.clamp(32., 124.), color, opacity: opacity.clamp(0., 0.85), sky }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lighting_is_continuous_at_dusk_dawn_and_day_rollover() {
        for t in [0, 12000, 12500, 13600, 14000, 22000, 23999, 24000] {
            assert!((night_weight(t) - night_weight(t-1)).abs() < 0.002);
            assert!((moon_weight(t) - moon_weight(t-1)).abs() < 0.002);
        }
        assert_eq!(night_weight(6000),0.);
        assert_eq!(moon_weight(18000),1.);
        assert_eq!(moon_weight(24000),0.);
    }
    #[test]
    fn fog_pressure_increases_without_blinding_players() {
        let day=profile(1,6000,None,0.,true);
        let night=profile(1,18000,None,0.,true);
        let late=profile(10,18000,Some(MoonTint::Red),1.,true);
        assert!(day.distance>night.distance && night.distance>late.distance);
        assert!(late.distance>=32.);
        assert!(late.opacity<=0.85);
    }
    #[test]
    fn four_moons_have_distinct_colors_and_off_settings_are_independent() {
        let moons=[MoonTint::Red,MoonTint::Yellow,MoonTint::Green,MoonTint::Blue];
        let baseline=profile(4,6000,None,0.,true);
        for (i,moon) in moons.into_iter().enumerate() {
            let daytime=profile(4,6000,Some(moon),0.,true);
            assert_eq!(daytime.color,baseline.color);
            assert!(daytime.sky.is_none());
            let night=profile(4,18000,Some(moon),0.,true);
            assert!(night.sky.is_some());
            assert!(night.color.iter().all(|c| (0.0..=1.0).contains(c)));
            for other in &moons[..i] {
                assert_ne!(night.color,profile(4,18000,Some(*other),0.,true).color);
                assert_ne!(moon.hud(),other.hud());
            }
        }
        assert_eq!(profile(10,18000,None,1.,false).opacity,0.);
        assert_eq!(profile(10,6000,Some(MoonTint::Red),1.,false).opacity,0.);
        let noon=profile(5,16000,None,0.,false);
        assert!(noon.sky.is_none());
        assert_eq!(noon.opacity,0.);
    }
    #[test]
    fn horde_fades_on_ticks_and_reverses_cleanly() {
        let mut f=0.;
        for _ in 0..40 { f=horde_step(f,true); }
        assert!((f-0.5).abs()<0.001);
        for _ in 0..50 { f=horde_step(f,true); }
        assert_eq!(f,1.);
        for _ in 0..90 { f=horde_step(f,false); }
        assert_eq!(f,0.);
    }
}
