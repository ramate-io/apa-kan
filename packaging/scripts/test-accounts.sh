#!/usr/bin/env bash
# Use a private acceptance bundle so the test-only game signer cannot ship.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(awk '$0 == "name = \"wasm-bindgen\"" {f=1;next} f && $1=="version" {gsub(/"/, "", $3);print $3;exit}' Cargo.lock)
bindgen="${APAKAN_TOOLS_DIR:-.tools}/wasm-bindgen-$version/bin/wasm-bindgen"
if [[ ! -x "$bindgen" ]]; then bindgen=wasm-bindgen; fi
cargo build --locked -p apa-kan-server --example account_fixture
cargo build --locked --release -p apa-kan-web-account --features acceptance --target wasm32-unknown-unknown
export ACCOUNT_ROOT
ACCOUNT_ROOT=$(mktemp -d)
trap 'rm -rf "$ACCOUNT_ROOT"' EXIT
cp -R apa-kan/game/web/account apa-kan/game/web/index.html "$ACCOUNT_ROOT/"
ln -s "$PWD/apa-kan/game/assets" "$ACCOUNT_ROOT/assets"
"$bindgen" "${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown/release/apa_kan_web_account.wasm" \
	--target web --no-typescript --out-dir "$ACCOUNT_ROOT/account" --out-name bindings
node packaging/web/smoke/accounts.mjs
