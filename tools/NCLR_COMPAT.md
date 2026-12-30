# NCLR loading compatibility (0.3.1)

The device's primary horizon-wasm-std-1.99.1.wasm has SHA-256:
c1d04e08fb402134fb849ae6cb5d5af518c1e5612d715a75b3757c2a5bd3ec5f.
The 0.3.0 guest linked but was refused with
Call { call: "Hooks::screen_action_pre", changed: false }.
The guest catalog advertised all generated exports even though the mod does not
implement this new hook. The other std candidates failed on Rust std symbols, not
on gameplay logic.

Run python3 tools/prepare_nclr_compat.py "$HORIZON_DIR" before building the mod
against a disposable, dedicated prepared SDK (already done by build.sh and CI). Do not share the modified SDK with unrelated mod builds, because their hooks may actually use the excluded exports. The guest omits only
both post-2.3.1 exports from CALLS (Hooks::screen_action_pre and ItemPart::supports_enchantment, neither implemented by this mod). It retains all other hashes and
checks. No game features, dependencies, IDs, or save formats are removed.
Re-evaluate the patch if the mod ever uses that hook.

For a device-shaped regression, run the script with --verifier before compiling
the host release verifier, then set ZA_VERIFY_NCLR_231=1 when
running it against the device std wasm. That test removes these two exports from the
host's contract table, not from the validation rules. NCLR 2.3.1 rejects the old guest. The newer verifier instead reports the two missing exports as warnings and can continue; the regression therefore also rejects those warnings. The fixed guest must link, initialize, and register without either unavailable-export warning. This is an
isolated loading check, not a substitute for gameplay testing on iOS.

The user confirms NCLR 2.3.1. Comparing the tagged V2.3.1 preparation script against V2.3.3 showed both new export declarations originate in the later nclr-named-abi overlay, which V2.3.1 does not apply.
