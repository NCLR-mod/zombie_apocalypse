# Emergency equipment regression (0.4.5–0.4.8)

- Original patrol blade: native sword behavior, extended durability.
- Original emergency launcher: manually driven single-use native arrow
  projectile, one rescue bolt and one durability point per survival shot. The native projectile is configured before the slot transaction; rejected payment discards it synchronously.
  The game item uses the existing vanilla crossbow texture and sounds.
  It is an abstract Minecraft survival tool, not a replica of a real weapon.
- Rescue bolts: inventory/hotbar/offhand ammo, not projectile pickup loot.
- Launcher shots attract nearby infected for a limited period even while
  wearing quiet boots. One shared cooldown per player prevents offhand or
  inventory switching from bypassing the delay.
- Equipment appears in the combat creative tab, crafting recipes and rare
  native cache loot. No external or self-drawn PNGs.

Run pure weapon rule tests and the JSON graph validator in CI. Device checks:
1. Craft the three items, verify the icon, item name, stack size and recipe.
2. Fire the launcher without ammo; it must not create a projectile or lose
   durability. Then fire with exactly one bolt and with a larger stack.
3. Fire towards a wall and towards an infected. Native collision, not manual
   target selection, must control projectile hits.
4. Rapidly click air and blocks, including swapping slots; the server cooldown
   must hold. The offhand must not independently fire the launcher.
5. At the last durability point the launcher must break only after a successful
   shot. Verify creative firing consumes nothing and spectator firing fails.
6. Try with ammo in the offhand. Save/reload and verify existing item wear and
   ammo remain correct. Pick up the spent projectile: it must yield no free
   arrows or rescue bolts.
7. On a loaded server, verify failed projectile creation rolls back the ammo
   and durability transaction, and does not leave a projectile behind.
8. Fire near infected while wearing leather boots: the noise alert must override
   quiet footsteps temporarily, then return to the normal range.

The device checks are not implied by a successful ABI verifier or CI compile.

## 0.5.3 equipment progression

The original fictional equipment uses three different native-arrow profiles
and vanilla item references, not external textures or firearm replicas.

| Tool | Cooldown (ticks) | Durability | Ammo | Noise radius / ticks |
| --- | ---: | ---: | --- | --- |
| Scout launcher | 12 | 180 | rescue bolt | 22 / 35 |
| Field launcher | 18 | 240 | rescue bolt | 36 / 60 |
| Heavy launcher | 32 | 320 | reinforced bolt | 48 / 90 |

The rescue axe uses the native iron axe template with 480 durability.
Each profile has its own native projectile speed, base damage, inaccuracy and
sound. Client interaction uses the native swing; no custom animation asset is
added. Verify the native animation actually appears on the target launcher.

9. Craft and loot all seven tools/ammo IDs. Upgrade the field launcher into
   the heavy launcher, and craft reinforced bolts from ordinary rescue bolts.
10. Test the scout and field tools with reinforced ammo only, and the heavy
    tool with ordinary ammo only. Neither should fire or spend an item.
11. After a heavy shot, swap to the scout and fire after the shared cooldown.
    The heavy noise expires independently, then the scout alert expires.
    A tagged custom arrow must not be detected as generic bow noise.
12. Verify the heavy noise can attract infected at more than 40 blocks
    horizontally when those entities are loaded. Then let it expire, and
    check that the regular scan radius resumes. Measure mobile FPS.
