#!/usr/bin/env bash
# Run with HORIZON_DIR pointing at a dedicated, disposable prepared NCLR Horizon checkout.
set -euo pipefail
root="$(cd "$(dirname "$0")" && pwd)"
sdk="$(cd "${HORIZON_DIR:-$root/../..}" && pwd)"
tool="${HORIZON_MOD_TOOL:-$sdk/target/fast/cargo-horizon-mod}"
[[ -d "$sdk/crates/horizon-mod-api" && -x "$tool" ]] || {
  echo 'Set HORIZON_DIR to the prepared Horizon tree and HORIZON_MOD_TOOL to cargo-horizon-mod.' >&2
  exit 1
}
python3 "$root/tools/prepare_nclr_compat.py" "$sdk"
stage="$(mktemp -d "$sdk/target/za-build.XXXXXXXX")"
trap 'rm -rf "$stage"' EXIT
cp -R "$root"/{Cargo.toml,horizon-mod.toml,src,assets,data,icon.png} "$stage/"
if [[ -f "$root/Cargo.lock" ]]; then cp "$root/Cargo.lock" "$stage/"; fi
cd "$stage"
"$tool" build --wasm
package="$stage/target/horizon-mod/zombie_apocalypse.hmod"
if [[ -n "${NCLR_STD_DIR:-}" ]]; then
  "${NCLR_VERIFY:-$sdk/target/fast/nclr-wasm-verify}" "$NCLR_STD_DIR" "$package"
fi
mkdir -p "$root/target/horizon-mod"
cp "$package" "$root/target/horizon-mod/惊变一百天.hmod"
