#!/usr/bin/env bash
set -euo pipefail

DEMO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WASM_CRATE="$DEMO_DIR/../lodalite-web-wasm"
WASM_OUT="$WASM_CRATE/target/wasm32-unknown-unknown/release/lodalite_web_wasm.wasm"

echo "[1/2] building Rust wasm guest"
(
  cd "$WASM_CRATE"
  cargo build --release --target wasm32-unknown-unknown
)

echo "[2/2] copying wasm into demo"
cp "$WASM_OUT" "$DEMO_DIR/lodalite.wasm"
ls -lh "$DEMO_DIR/lodalite.wasm"

exec python3 "$DEMO_DIR/serve.py"
