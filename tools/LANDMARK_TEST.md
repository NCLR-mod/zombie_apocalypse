# Larger original landmarks (0.5.2)

Three additional native jigsaw structures use original block layouts and
existing Minecraft block appearances. Existing five small templates and
their loot tables remain byte-identical after regeneration.

| Landmark | Dimensions (X x Y x Z) | Loot chests | Native stair blocks |
|---|---:|---:|---:|
| city_avenue | 46 x 14 x 46 | 16 | 16 |
| county_hospital | 42 x 14 x 38 | 11 | 8 |
| relief_compound | 44 x 10 x 38 | 12 | 4 |

- City avenue: three-story residential wing, two-story market and office,
  workshop/garage, open roads, rubble and block-built vehicles.
- County hospital: three floors, two stair flights, separated treatment/ward
  wings, central corridors, medical storage and open ambulance bay.
- Relief compound: breached perimeter, two-story barracks, recovery
  supplies, secured-looking storage hall, repair shed and loading platform.
- Seven new lazy loot tables differentiate housing, markets, medical wards,
  storage and equipment. Higher-value supplies have conservative relative
  weights: no guaranteed weapon or antibiotic in each chest.
- Native placement is constrained to compatible flat biomes/height and modest
  terrain variation; new structures are rarer than the small outposts
  (spacing 38, 44, 52 chunks). No runtime block-placement loop, no extra
  resident mobs or force-loaded chunks. Large templates have hard bounds on
  placed blocks; compressed NBT total is under 100 KiB.
- The validator checks membership in the structure sets and pool, chunk
  spacing/salts, palette, position bounds, loot availability, native stairs
  and connectivity from a public road to every new loot chest using explicit
  two-block head clearance and supported one-block transitions. This is not
  a substitute for native collision, terrain rotation or mobile gameplay.

Test on NCLR 2.4.1:
1. Start a new structures-enabled world or explore unopened chunks of a
   backed-up save. Use vanilla locate for zombie_apocalypse:city_avenue,
   zombie_apocalypse:county_hospital and zombie_apocalypse:relief_compound.
2. Walk from roads through entrances and all stairs at each rotation. Open
   the chests on all floors. Check no terrain obstruction or floating
   unwritable loot, including hills at the accepted terrain range.
3. Verify the five small landmarks still generate with the same loot; large
   sites are deliberately rarer. Existing chunks are not rewritten.
4. Profile terrain-generation frame times on mobile around the largest
   building; no in-world spawn loop or extra chunk requests are added.
5. Open and reload the generated chests. Native loot does not regenerate.
