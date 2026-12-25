#!/usr/bin/env bash
# Rehearse locally. Requires the v0.2.0 Git object and a pgvector-enabled
# PostgreSQL installation. No production or staging settings are read.
set -euo pipefail
cd "$(dirname "$0")/../.."
release=c1bd7f051729e80dfee3ceb5930fc9fdcbd0cf24
git cat-file -e "$release^{commit}"
for tool in initdb pg_ctl psql cargo node; do
  command -v "$tool" >/dev/null || { echo "Missing $tool" >&2; exit 1; }
done
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
mkdir "$work/previous" "$work/source"
git archive "$release" | tar xf - -C "$work/source"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
case "$CARGO_TARGET_DIR" in
  /*) ;;
  *) CARGO_TARGET_DIR="$PWD/$CARGO_TARGET_DIR" ;;
esac
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
build=(cargo build --locked -p apa-kan-server -p apa-kan-admin --bins)
(cd "$work/source" && "${build[@]}")
cp "$CARGO_TARGET_DIR"/debug/{apa-kan-server,apa-kan-admin,ododo-migrate} "$work/previous/"
"${build[@]}" --example verify_login
(cd deploy/gcp && python3 -m unittest)
ODODO_PREVIOUS_BIN="$work/previous" node packaging/web/smoke/admin.mjs
