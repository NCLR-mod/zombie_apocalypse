"""Refuse mismatched mod metadata and accidental dependency version edits."""
from pathlib import Path
import tomllib
root=Path(__file__).resolve().parents[1]
def read(name):
    return tomllib.loads((root/name).read_text(encoding="utf-8-sig"))
p=read("Cargo.toml")["package"]
m=read("horizon-mod.toml")
lock=read("Cargo.lock")["package"]
assert p["name"]==m["id"]=="zombie_apocalypse"
own=[package for package in lock if package["name"]==p["name"]]
assert len(own)==1 and "source" not in own[0]
assert p["version"]==m["version"]==own[0]["version"], (p["version"],m["version"],own)
# The pinned SDK's current tested 0.5-series heck release is 0.5.0. A
# deliberate dependency upgrade must update the lock and this regression.
heck=[x for x in lock if x["name"]=="heck"]
assert len(heck)==1 and heck[0]["version"]=="0.5.0", heck
print(f"Cargo manifest, lock and hmod agree: {p['name']} {p['version']}")
