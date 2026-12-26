#!/usr/bin/env bash
# Builds the component, checks and tests the package and packs enclosures.zip (without tests).
set -euo pipefail
cd "$(dirname "$0")"
CLI="${SOLIDCRAFT_CLI:-solidcraft-cli}"
(cd crate && cargo test --quiet && cargo build --release --target wasm32-unknown-unknown)
wasm-tools component new crate/target/wasm32-unknown-unknown/release/enclosures.wasm -o enclosures/enclosures.wasm
"$CLI" plugin check enclosures
"$CLI" plugin test enclosures --require-cases
SOLIDCRAFT_CLI="$CLI" node scripts/check-reuse.mjs enclosures
rm -f enclosures.zip
(cd enclosures && zip -rq ../enclosures.zip plugin.json enclosures.wasm icons choices)
echo "done: enclosures.zip"
