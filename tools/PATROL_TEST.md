# Armored infected patrol radio event (0.4.9)

Original additional survival event: from day 8, every seventh day in the
daytime, a survivor radio message reports a single armored infected carrying
supplies. It is a native zombie with a gold helmet, chainmail chestplate, glow
and the existing 20-health outbreak bonus. Player-caused defeat on that day
adds one antibiotic, four to eight rescue bolts and three to six bread to
native drops, scaled modestly by progression. Ordinary zombies cannot give
this reward. No third-party textures or prerendered content are added.

The event only operates in the Overworld, avoids active hordes, uses already
loaded, naturally supported, open locations 24–34 blocks from the selected
player, and never mutates terrain or forces new chunks. There are at most six
candidate probes every 200 ticks, up to twelve attempts for the scheduled day.
A world-scoped checksummed high-water mark reserves a single encounter before
spawn and marks a single claim before drops. A failed or interrupted spawn
can conservatively skip the day's encounter; an invalid marker is preserved,
and a failed write cannot spawn or produce extra supplies. No forced
persistence or replacement after despawn. An encounter may be missed in caves
or unloaded terrain or if the scheduled time is skipped. Native drops can
be collected by other players; no automatic inventory delivery is implied.

Pure tests: schedule boundaries; no event overlap with hordes; no repeat after
clock changes; single eligible reward; corruption rejection; bounded prizes.

Device checks (NCLR 2.4.1):
1. On day 8 in open terrain, wait after time 2000. Check the radio announcement,
   gold helmet, glow, health, pursuit and coordinate accuracy. No event on
   other days. Natural zombie appearances and equipment remain unchanged.
2. Kill the patrol as a survival player; verify native drops plus specified
   supplies. Environment/creative kills or ordinary zombies do not award them.
3. Reload before/after killing; no second patrol or repeated claim that day.
   Move away and unload its chunk; no automatic replacement. Time manipulation
   cannot replay already reserved patrol days.
4. Stay underground, in unloaded terrain, or in another dimension. The event
   must not place blocks, load chunks, or summon a mob inside terrain.
5. Corrupt the marker in a backup copy of a world; it must not be overwritten.
   Verify separate worlds remain independent.
6. Check mobile frame pacing around active hordes/camp visits; the patrol
   does not add an encounter during an active horde.

## 0.5.4: Special infected and day 100

The same single durable marker supports multiple original native zombie roles.
The first two encounters remain armored; starting on day 22, deterministic
world-seed/day selection chooses armored, runner or crossbow infected.
Their vanilla helmets and armor identify each role; they use the shared native
melee/ranged combat and progression attributes. Regular zombie spawns and all
existing infection textures remain unchanged.

- Armored: gold helmet, chain armor, stone sword; +20 health and slightly
  lower speed; antibiotics, rescue bolts, food.
- Runner: leather armor, no held weapon; +8 health, faster movement and
  slightly reduced damage; field dressings, food and rescue bolts.
- Crossbow infected: chain helmet, iron chestplate, native crossbow;
  +14 health, slightly higher damage; reinforced bolts and medical supplies.
- Day 100 only: special elite with diamond helmet and iron gear, +40 health,
  +30% base attack, modestly faster movement. A player-caused defeat on the
  same world day awards a heavy launcher, 12 reinforced bolts and 2 antibiotics.
  This completes the optional challenge, not the entire world or a scripted
  evacuation. Normal survival proceeds past day 100.

Night/moon modifiers still apply; all roles follow the existing movement
budget and total movement attribute cap is 0.54. The finale may trigger
throughout day 100 rather than just the normal morning window, still never
during an active horde. The encounter can be missed by skipping day 100,
remaining underground, failure to find safe loaded ground, a failed save,
or a horde occupying the available time. No forced world changes, extra
chunks or duplicate rewards are introduced. Day 100 is inserted into the
existing scheduled-day set; old valid patrol records still decode.

Additional device checks:
7. Test day 22 onward with different world seeds. Check distinct native armor,
   speed/health, melee versus crossbow behavior, native projectile collision,
   and role-specific loot. Equipment should not be overwritten by random kits.
8. Test day 100 at daytime and nighttime, including after a horde ends.
   Exactly one native elite may be reserved on that day; kill it on day 100
   and verify all three rewards and the completion notice. Reload before
   defeat, after defeat, and after subsequent day changes. Verify no repeats.
9. Upgrade an existing world containing a legacy elite; the old marker and
   old gold-helmet elite still grant the original reward if eligible.
10. Explicitly test failed tag write, absent equipment registration, failed
    world file access, and unsuccessful spawn; no duplicate awards.
