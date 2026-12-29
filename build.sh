#!/usr/bin/env bash
# 构建流程：源码 -> cargo-horizon-mod 产物 -> std 符号对齐 -> SDK 校验器。
set -euo pipefail

ROOT=/home/user/Doubao/chats/38457306144666114
SRC=$ROOT/zombie-apocalypse-mod
S=$ROOT/sdkfinal/sdk-tree/target/mod-build/standalone/zombie_apocalypse
DELIVER=$ROOT/惊变一百天.hmod
RAW=$S/target/horizon-mod/zombie_apocalypse.hmod
STD=$ROOT/nclr-repo/ios/wasm-std/horizon-wasm-std-1.99.1.wasm  # NCLR 2.31 自带的标准库

mkdir -p "$S/src" "$SRC/target/horizon-mod"
rm -f "$S/src"/*.rs
cp "$SRC/src/"*.rs "$S/src/"
cp "$SRC/horizon-mod.toml" "$S/"
if [[ -f "$SRC/icon.png" ]]; then
  cp "$SRC/icon.png" "$S/icon.png"
fi
rm -rf "$S/assets" "$S/data"
for d in assets data; do
  if [[ -d "$SRC/$d" ]]; then cp -r "$SRC/$d" "$S/"; fi
done
sed -E \
  -e 's#(horizon-mod-api = \{ path = ")[^"]*#\1../../../../crates/horizon-mod-api#' \
  -e 's#(horizon-core = \{ path = ")[^"]*#\1../../../../crates/horizon-core#' \
  "$SRC/Cargo.toml" > "$S/Cargo.toml"

export RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}"
export RUSTUP_TOOLCHAIN="${RUSTUP_TOOLCHAIN:-1.99.1-x86_64-unknown-linux-gnu}"
export PATH="$HOME/.rustup/toolchains/1.99.1-x86_64-unknown-linux-gnu/bin:$HOME/.cargo/bin:$PATH"
cd "$S"
"$ROOT/sdkfinal/sdk-tree/target/fast/cargo-horizon-mod" build --wasm

python3 "$SRC/tools/realign_std.py" "$RAW" "$DELIVER" --std "$STD"

cd "$ROOT/sdkfinal"
python3 tools/verify_mod.py "$DELIVER" --lock sdk-lock.json --std-dir "$ROOT/nclr-repo/ios/wasm-std"

python3 - "$SRC/horizon-mod.toml" "$DELIVER" <<'PY'
import hashlib, re, sys, zipfile
manifest_path, hmod_path = sys.argv[1], sys.argv[2]
wasm = zipfile.ZipFile(hmod_path).read("mod.wasm")
sha = hashlib.sha512(wasm).hexdigest()
s = open(manifest_path, encoding="utf-8-sig").read()
s = re.sub(r'sha512\s*=\s*"[0-9a-fA-F]{128}"', 'sha512 = "%s"' % sha, s)
open(manifest_path, "w", encoding="utf-8-sig").write(s)
print("synced horizon-mod.toml sha512:", sha)
PY

cp "$DELIVER" "$SRC/target/horizon-mod/zombie_apocalypse.hmod"
echo "ok: $DELIVER"