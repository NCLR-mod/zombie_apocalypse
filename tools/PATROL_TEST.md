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
