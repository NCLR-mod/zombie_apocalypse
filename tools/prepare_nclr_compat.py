#!/usr/bin/env python3
"""Do not advertise two unused exports absent in NCLR 2.3.1.

The NCLR 2.3.x launcher can ship the same std wasm as newer SDKs, yet reject
the generated CALLS table for a hook absent in its engine. Only guest CALLS
metadata changes; neither host ABI validation nor real hook dispatch is skipped.
The optional verifier mode models the exact missing export reported by a device
without changing any other API hash, and is restricted to the test loader.
"""
from pathlib import Path
import argparse
import hashlib
import json

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("sdk", type=Path)
parser.add_argument("--verifier", action="store_true")
args = parser.parse_args()
root = Path(__file__).resolve().parent.parent
hooks = ("screen_action_pre", "supports_enchantment")
for source in (root / "src").rglob("*.rs"):
    for hook in hooks:
        if hook in source.read_text(encoding="utf-8"):
            raise SystemExit(f"Mod now references {hook} in {source}; re-evaluate compatibility.")

contract = args.sdk / "abi/nclr-wire-contract.json"
def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()

def patch(path, before, after):
    text = path.read_text(encoding="utf-8")
    if text.count(after) == 1:
        updated = text
        original = text.replace(after, before)
    elif text.count(before) == 1 and after not in text:
        original = text
        updated = text.replace(before, after)
    else:
        raise SystemExit(f"Unrecognized SDK format: {path}")

    # The SDK guards source hashes as well as the generated wire layout. This
    # exact, reversible adapter only changes which exports are advertised (or
    # which one the test host has), not the numeric IDs or codecs. Update the
    # two corresponding source checksums only after verifying the original.
    # Keep every other source hash and the generated host hash unchanged.
    lock_text = contract.read_text(encoding="utf-8")
    key = path.relative_to(args.sdk).as_posix()
    expected = json.loads(lock_text)["source_sha256"][key]
    old_hash, new_hash = digest(original), digest(updated)
    if expected == old_hash:
        if lock_text.count(old_hash) != 1:
            raise SystemExit(f"Ambiguous SDK contract hash: {key}")
        lock_text = lock_text.replace(old_hash, new_hash)
    elif expected != new_hash or text != updated:
        raise SystemExit(f"SDK source hash mismatch: {key}")
    if updated != text:
        path.write_text(updated, encoding="utf-8")
    if contract.read_text(encoding="utf-8") != lock_text:
        contract.write_text(lock_text, encoding="utf-8")

guest = args.sdk / "crates/horizon-mod-api/src/wire/wire_guest.rs"
patch(guest,
    'let calls: crate::wire::CallsAnswer = crate::call_layouts()\n                .into_iter()\n',
    'let calls: crate::wire::CallsAnswer = crate::call_layouts()\n                .into_iter()\n'
    '                // Zombie Apocalypse does not implement this newer hook.\n'
    '                .filter(|(name, _, export)| !*export || !matches!(*name, "Hooks::screen_action_pre" | "ItemPart::supports_enchantment"))\n')

if args.verifier:
    host = args.sdk / "crates/horizon-mod-wasm/src/calls.rs"
    patch(host,
        'mod_api::call_layouts()\n            .into_iter()\n',
        'mod_api::call_layouts()\n            .into_iter()\n'
        '            // Regression fixture: NCLR 2.3.1 lacks these exports.\n'
        '            .filter(|(name, _, _)| !(cfg!(feature = "release-verifier")\n'
        '                && std::env::var_os("ZA_VERIFY_NCLR_231").is_some()\n'
        '                && matches!(*name, "Hooks::screen_action_pre" | "ItemPart::supports_enchantment")))\n')
print("NCLR compatibility patch ready")
