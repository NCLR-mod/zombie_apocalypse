# Mobile spawn work budget (0.5.1)

The prior infection outbreak attempted 25 native summons in a single server
tick, and natural-spawn extras could attempt many more in late-game bursts.
Now extra work uses a bounded shared scheduler. Normal vanilla/native spawn
weights and the stage-dependent random clone probabilities are unchanged.
The ordinary natural population is not deleted or suppressed by the queue.

- The original 10 type-001, 10 type-002 and 5 worm outbreak recipe is queued
  interleaved. Each queued native spawn is attempted once in an already
  loaded, solid-supported air column, avoiding the player's original cell.
- At most four natural source requests are expanded per tick; at most six
  combined extra native spawn attempts (including failed placement) execute
  per tick, sharing four/two when both queues are busy. The existing horde
  also retains its independent six-per-tick budget. Work expires instead
  of accumulating indefinitely; queue caps are 64 source requests,
  96 natural extras and 100 outbreak members. Under extreme saturation or
  blocked terrain, some optional extra spawns are conservatively skipped.
- Boosted worms/outbreak zombies carry native save tags at summon time.
  Removed the stale numeric-ID-only worm boost fallback. Native entity UUIDs
  still guard cached attributes. Outbreak messages now say infected appear
  nearby, rather than graphic horror descriptions.
- Cure/expiry state is checkpointed immediately on outbreak scheduling. The
  repeated native expiry callbacks are suppressed for ten seconds per player. The
  short-lived pending work is intentionally not persisted: leaving the world
  may skip remaining extras, but will not replay an outbreak from a work queue.

Pure rules tests verify 10/10/5 composition, fair bounded work and native
boost role tags. Device checks:
1. Trigger a full infection outbreak in open terrain; confirm types appear
   progressively, without a 25-spawn single-tick stall. Confirm ordinary
   mobs and natural spawn rates remain normal under light load.
2. Trigger several outbreaks and a horde while exploring late-stage terrain.
   Compare frame time and TPS on mobile, not just average FPS; no extra
   chunk loads or unbounded work should accumulate.
3. Test a cave, a solid room or a just-unloaded chunk; failed placement must
   not overwrite blocks, force chunks, or keep retrying forever.
4. Exit/re-enter during an outbreak; already saved mobs retain their boost
   and remaining queued extras are not replayed. Fight a new worm after
   an old boosted worm despawns; it must not inherit the stale ID bonus.
5. Verify stage 5+ natural worms receive the same 15-health maximum and
   stage 5+ outbreaks retain the intended native health bonus.
