#!/usr/bin/env bash
# Builds the engine for the browser and checks the course.
# Needs Rust with the wasm32-unknown-unknown target, and wasm-bindgen-cli in the version that
# Cargo.lock names. wasm-opt makes the file a third smaller and is used when it is there.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown -p lowstack-engine-wasm
wasm-bindgen --target web --no-typescript --out-name engine --out-dir web/generated \
  target/wasm32-unknown-unknown/release/lowstack_engine_wasm.wasm
mkdir -p web/public/engine
if command -v wasm-opt > /dev/null; then
  wasm-opt -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    web/generated/engine_bg.wasm -o web/public/engine/engine.wasm
else
  cp web/generated/engine_bg.wasm web/public/engine/engine.wasm
fi
rm web/generated/engine_bg.wasm
cargo run --release -q -p lowstack-course -- web/generated
ls -l web/public/engine/engine.wasm web/generated
