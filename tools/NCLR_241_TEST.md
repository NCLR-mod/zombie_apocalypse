# NCLR 2.4.1 build target

The release workflow now pins NCLR tag V2.4.1 and checks its commit
d60bdcfed094a11240c51a210af560978ebfb60f before running its own Horizon
preparation script. The former V2.3.3 target was two commits behind.
The V2.4.1 SDK overlay adds a WASM module precompilation patch touching
host loader/cache files, not this mod's guest content.

Keep the regression for the NCLR 2.3.1 missing unused export declarations:
the guest never implements those hooks, and the compatibility fixture
does not skip the other loader checks. The build still validates the
unmodified prepared host loader's native call layout first, followed by
the old missing-export fixture. The cache key includes the exact NCLR
revision and compatibility script hash; no old SDK binary is reused.

Passing both CI checks verifies packaging, import compatibility,
initialization and registration with the prepared SDK. It does not
prove loading or gameplay performance on a real iOS installation.
On the target device, remove the older installation of the same mod ID,
install the new .hmod and inspect the load status. Test a backup world
and a fresh world, particularly large structures, projectile inventory
transactions, late-day patrols and the day 100 challenge.
