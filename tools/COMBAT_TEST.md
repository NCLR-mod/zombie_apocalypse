# 0.4.2 combat verification

This development branch keeps the 0.4.1 gameplay/asset baseline. The new
combat controller uses the native mob movement, mining job and projectile
interfaces. The percentages below are independently chosen defaults, not
an assertion of exact parity with any Java modpack.

| Stage | New equipment on otherwise empty vanilla zombie hands |
| --- | --- |
| 3 | 12% stone sword |
| 4 | another 10% pickaxe |
| 5 | another 8% shield carrier |
| 6 | another 7% bow |
| 7 | another 5% crossbow |

An entity's saved kit marker prevents rerolling after a chunk reload. Existing
equipped items are not replaced. Custom infected models keep melee attacks until
they have verified held-item attachment points. Bow/crossbow shooting has a
charge time and cooldown, requires line of sight and spawns native non-pickup
arrows. Shields use a time-limited frontal damage reduction with sound and wear.
Custom hold/draw/block poses remain future rendering work.

## Automated checks

CI runs the pure Rust rules tests separately and then builds and validates
the actual WASM and hmod with the dedicated Horizon compatibility fixture.

## Manual NCLR checks (not simulated by CI)

- Day 21 onward: inspect a large sample of freshly loaded vanilla zombie
  equipment, including existing held items and save/reload.
- Day 31: obstruct a pursuing zombie with a two-block wall; ensure it tries
  walking first, then shows native cracks only when stuck. Set mobGriefing
  false and verify a pending break job stops and no pillars are placed.
- Day 51: verify pillars only beneath grounded zombies with sufficient
  overhead clearance; test a low roof and a player occupying the block.
- Day 61: verify a high jump actually carries the zombie forward; observe
  that nearby blocked zombies do not repeatedly destroy unrelated blocks.
- At later stages: shield only reduces a frontal hit during its cooldown
  window; rear/side hits, fire and fall damage retain normal damage.
- Bow and crossbow: verify target acquisition, draw time, actual arrow
  impact, cancellation when a wall obstructs the shot, no collectible arrows,
  no firing at creative/spectator players, and melee at close distance.
- Test a large horde with a short mobile render distance, including entering
  and leaving a building and reentering the world. Measure frame rate and
  server tick timing rather than assuming the new budgets guarantee a speedup.
- Daylight protection is an approximation for direct sky exposure; check
  ordinary sunlight against lava, campfire and deliberate fire damage.
