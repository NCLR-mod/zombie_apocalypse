# Integration hardening (0.4.8)

- Native projectile creation/configuration runs outside the inventory
  transaction (some host backends impose different restrictions on world and
  slot mutations). If payment or durability mutation fails, discard the
  projectile before returning from the same synchronous use callback.
- Main-hand air use is acknowledged client-side for the otherwise inert
  launcher template; the server still owns ammo, durability and shot timing.
- Exact emerald payment can directly replace the newly freed slot. Larger
  stacks use the existing transaction and inventory insertion.
- Survivor station placement probes at most 32 candidate points per attempt;
  rotating probe order avoids repeatedly searching the same blocked cells.
  A positively observed missing role tag on a fresh resident causes a
  conservative reservation rollback only if the fresh entity is discarded.
- CI caches only the host CLI, NCLR verifier and standard wasm, scoped by an
  exact SDK/Rust/architecture/OS/fixture/dependency identifier. SHA-512 checks
  gate cache use. Cache unavailability or corruption falls back to a normal
  build, and each package is still independently built and verified. A new
  branch or cache scope can be cold; actual speedup depends on cache availability.
  Save the independently successful tool build before the guest compilation,
  so a guest-specific compiler error does not invalidate the SDK cache.
- Fix the generated SDK API type mismatches reported by the 0.4.7 compile:
  server entity UUID access requires a mutable host and native NBT JavaString
  accepts a borrowed string slice rather than an owned String.

No changes to the existing binary textures, structures, event save schema, mod
ID or weapon/medical prices. The real device interaction checks in
WEAPONS_TEST.md, SURVIVORS_TEST.md and PERSISTENCE_TEST.md are still needed.
