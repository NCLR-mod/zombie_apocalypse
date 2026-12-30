# World event checkpoints and mobile work (0.4.7)

A versioned, checksummed world-data file saves the next horde day, warning
markers, active event ID, remaining timer, spawn credits and partial/pending
infections. Native effects and entity data still belong to the game save.
No ephemeral entity IDs are serialized. Tagged horde participants are rebound
from the resident world after reload and from the ordinary nearby-combat scan.
Boosted outbreak mobs retain their health bonus through native tags.

Normal checkpoints run every 100 ticks, with immediate updates on key horde
transitions and a clean-stop flush. A small reservation of up to 24 spawn
credits is charged to the save before spawning. A crash may conservatively
lose unused reserved credits instead of reissuing them; a clean stop restores
unused credits. The horde's initial target remains 150–300, with a total new
spawn cap of three times that target across the event. Native existing zombies
are not deleted. If world-data writes fail, gameplay remains available and a
one-time warning explains that progress may not survive reloading. An invalid
file is preserved and not silently overwritten. A late-game world upgrading
without a prior checkpoint schedules the next horde for the following day.

The same nearby combat scan now recognizes fresh native projectiles, removing
the redundant arrow-detection world query. Creeper adjustment is limited to
nearby players every 40 ticks, maximum 32 changes per pass, and uses UUID-aware
tracking. The vial conversion now consumes exactly one vial and rolls back
when the new filled vial cannot fit, instead of destroying the rest of a stack.

Standalone tests check checkpoint round trips, bounded record counts, corruption
rejection, and reservation accounting. Device verification:
- Start a horde, play for a minute, exit normally, reopen. Check timer and wave
  schedule continue, existing infected retain membership, and a second initial
  wave is not generated.
- Force-close during a batch, then reopen. Verify the event can continue with
  at most a small conservative loss of pre-reserved spawn credits. This depends
  on the engine's atomic world-data save and consistent loaded chunk data.
- Test corruption and missing/failed storage separately. Corrupt bytes must not
  be overwritten; an unavailable store must not crash the world.
- Test two separate worlds with identical seeds. Their event progress and camp
  markers must remain independent.
- Take four infection hits, save/reload, take one more. Infection should begin;
  curing must remove the pending state. Native effect duration remains saved by
  the game.
- Fill one of eight empty vials with water, then fill a single vial. Confirm the
  other seven remain, and full inventory does not consume the empty vial.
- Measure frame rate during day 45+ hordes, native projectile attacks, and
  camp visits on an actual NCLR mobile device. CI does not measure in-game FPS.
