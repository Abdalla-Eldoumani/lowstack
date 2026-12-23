#!/usr/bin/env bash
# Builds the website for the server in this repository, with a compressed copy of every file next to it.
# Run build-engine.sh first.
set -euo pipefail
cd "$(dirname "$0")/../web"

API=/api npx next build
find out -type f \( -name '*.html' -o -name '*.js' -o -name '*.css' -o -name '*.txt' -o -name '*.wasm' -o -name '*.svg' \) \
  -exec gzip --keep --best --no-name {} +
du -sh out
