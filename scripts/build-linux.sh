#!/usr/bin/env bash
# Build the portable Linux client (iced).
# Tested command line only on Ubuntu 22.04; this script is provided for
# completeness and has NOT been run in this repo's Windows-only measurement session.
set -euo pipefail
cd "$(dirname "$0")/.."

# Build prerequisites (Ubuntu 22.04):
#   sudo apt install build-essential pkg-config libxkbcommon-dev libwayland-dev \
#        libxcb1-dev libx11-dev libxrandr-dev libxi-dev libxcursor-dev \
#        libfontconfig1-dev libfreetype6-dev
#
# iced uses tiny-skia (CPU raster). Archived shells (archive/egui, archive/gpui)
# are standalone packages and are not built here.

TARGET_DIR="${TARGET_DIR:-target}"

cargo build --release -p mqttc-iced

mkdir -p dist
cp "$TARGET_DIR/release/mqttc-iced" dist/mqttc-iced
cp tools/bench/fixtures/mqttc.json dist/mqttc.json

ls -l dist
