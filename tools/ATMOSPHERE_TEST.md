# NCLR atmosphere regression (0.4.3)

This change uses the engine's atmospheric fog and sky-color hooks. It does not
replace the moon sprite, change recipes, move world blocks, add textures or
spawn particles. Original gameplay values and payload schema remain intact.

The standalone tests in `src/atmosphere_rules.rs` check continuous twilight,
distinct moon colors, independent settings, minimum fog distance and
tick-based horde transitions. CI builds the WASM and checks both verifier
fixtures before packaging.

Device checks (not implied by the CI result):
- In a survival overworld, compare daytime, sunset, midnight and dawn; paths
  should remain readable and fog should fade, not flash, near day boundaries.
- Set day/time to a special moon date using the existing mod commands and
  verify the four HUD/sky/fog colors and the unchanged event perks.
- Compare fog-on/moonlight-off and fog-off/moonlight-on with both disabled.
  Fog-off must preserve vanilla fog ranges; moonlight-off suppresses colored
  sky and fog, while the event name still retains its HUD color.
- Trigger a horde. Fog should gradually thicken over about 80 client ticks and
  recede upon its end; frame rate should not change the duration.
- Enter water, lava or powder snow; the native fog should remain in control.
- Switch dimensions while infected: only the infection countdown should stay.
  Return to the overworld, then leave the world; the sky must not remain tinted.
- Open a server that does not send the mod's HUD payload; no persistent altered
  atmosphere may occur after the previous snapshot expires (at most 80 ticks).
