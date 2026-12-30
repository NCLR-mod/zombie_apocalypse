# Original abandoned structures (0.4.4)

- Five templates across four native jigsaw structure sets, 38 lazy loot chests.
- Both district layouts contain a clinic, residential rooms, supply store,
  workshop or other shelter rooms, two-story structures with stairs, and a road.
- Roadside outpost and distinct survivor station: smaller roadside plots with medical and
  supply caches. Emergency depot: rarer separate set with ammunition/food and
  a chance of defensive gear.
- Native blocks only: no self-drawn textures, external maps, runtime structure
  spawning loops or persistent mob entities. New terrain generation is required.

Local validator decodes compressed NBT, checks unique block coordinates, palette
indices, bounds, two-block clearance at each chest, support below its approach,
loot tables/referenced custom items, structure pools and unique salts. It runs
before the regular CI WASM build.

In-game checks for NCLR (not covered by the offline parser):
1. Create a new survival world with structures enabled; explore flat overworld
   biomes or use vanilla locate for `zombie_apocalypse:ruined_district`,
   `zombie_apocalypse:roadside_outpost`, `zombie_apocalypse:emergency_depot`, and `zombie_apocalypse:survivor_station`.
2. Check placement orientation, foundation height, roof/stair access, unloaded
   chunk edges and both variants of the district/outpost.
3. Open each role of loot chest, verify supplies resolve, and reopen the world
   to verify containers persist rather than refilling on reload.
4. Explore several newly generated regions on a mobile device; no worldgen
   stalls or large block-entity count increase should occur beyond native
   structure placement. Already generated chunks remain untouched.
