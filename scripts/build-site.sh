#!/usr/bin/env bash
# Builds the website for the server in this repository, with compressed copies of every file next to it.
# Run build-engine.sh first.
set -euo pipefail
cd "$(dirname "$0")/../web"

API=/api npx next build
node ../scripts/compress.mjs out
du -sh out
