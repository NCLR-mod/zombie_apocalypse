# Inhabited survivor station (0.4.6–0.4.8)

The original survivor station now has a distinct native structure ID. Only
nearby, already-loaded station pieces are eligible. The camp receives one
native iron golem and two native villagers (medic and supplier). No copied
characters, manually painted textures or additional world generation loops.

Each role is reserved in a world-scoped, atomic marker file before spawning.
The role is never automatically respawned after death. If the spawn itself
returns failure, its reservation is reverted when possible. An interrupted
write can conservatively leave a role absent; it must never intentionally
replenish a killed resident. A corrupt marker is treated as unusable.
A temporarily unreadable marker additionally gets an existing-tag check;
if storage cannot be written, no spawn occurs.

The native golem has regular melee/navigation. A bounded camp-only target
check helps recognize custom infected. Other villagers and golems are not
modified. Villagers retain native profession trading; main-hand emerald
interactions offer the original emergency exchanges (6 emeralds for one
antibiotic, 3 for four rescue bolts). Payment and insertion use the item
transaction API; an unavailable inventory slot must roll back the exchange.

Device verification:
1. Locate a new survivor station in a new chunk and approach it. Check one
   golem, one medic and one supplier appear gradually on clear ground, never
   floating, in blocks, in water, or inside another resident.
2. Wait, walk out of chunk range, reload the world. No duplicate residents.
   Kill one and reload: the station must not regenerate that resident.
3. Spawn custom infected nearby; native guard attacks when appropriate.
   Unrelated golems/villagers elsewhere remain vanilla.
4. Right-click a medic holding exactly 6 emeralds; verify one antibiotic is
   delivered. Try with 5. With exactly 6 and a full inventory, the product should replace the freed payment slot. Try with a full inventory and more than 6 emeralds,
   where the payment slot cannot fit the product: payment must roll back.
5. Right-click the supplier with three emeralds; four rescue bolts should be
   delivered. Normal hand interactions still open native merchant trading.
6. Open two worlds with identical seed: their station role markers are
   independent. Back up/reopen a world: markers travel with that save.
7. Test on NCLR 2.4.1. The built-in native structure-bounds call and merchant
   behavior are not covered by a pure rules test or WASM ABI verifier.
