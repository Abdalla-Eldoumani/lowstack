#!/usr/bin/env bash
# Builds the engine for the browser and checks the course.
# Needs Rust with the wasm32-unknown-unknown target, and wasm-bindgen-cli in the version that
# Cargo.lock names. wasm-opt is left out on purpose: it saves 3 % after compression, and the
# version that Ubuntu ships breaks the engine's second table.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown -p lowstack-engine-wasm
wasm-bindgen --target web --no-typescript --omit-default-module-path --out-name engine --out-dir web/generated \
  target/wasm32-unknown-unknown/release/lowstack_engine_wasm.wasm
mkdir -p web/public/engine
mv web/generated/engine_bg.wasm web/public/engine/engine.wasm
cargo run --release -q -p lowstack-course -- web/generated
ls -l web/public/engine/engine.wasm web/generated
