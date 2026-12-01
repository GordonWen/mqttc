#!/usr/bin/env bash
# Build the portable macOS client (iced; Apple Silicon or Intel).
# Requires Xcode Command Line Tools. NOT exercised in this repo's Windows-only
# measurement session; provided for completeness.
set -euo pipefail
cd "$(dirname "$0")/.."

# Common prerequisites:
#   xcode-select --install
# iced uses tiny-skia (CPU raster). Archived shells (archive/egui, archive/gpui)
# are standalone packages and are not built here.
# Universal binary example:
#   rustup target add aarch64-apple-darwin x86_64-apple-darwin

TARGET_DIR="${TARGET_DIR:-target}"

cargo build --release -p mqttc-iced

mkdir -p dist
cp "$TARGET_DIR/release/mqttc-iced" dist/mqttc-iced
cp tools/bench/fixtures/mqttc.json dist/mqttc.json

# Optional .app wrapper (portable ad-hoc bundle, no signing):
if [[ "${MAKE_APP:-0}" = "1" && -f dist/mqttc-iced ]]; then
    APP="dist/mqttc.app"
    rm -rf "$APP"
    mkdir -p "$APP/Contents/MacOS"
    cp dist/mqttc-iced "$APP/Contents/MacOS/mqttc"
    cat > "$APP/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>mqttc</string>
  <key>CFBundleExecutable</key><string>mqttc</string>
  <key>CFBundleIdentifier</key><string>dev.mqttc.iced</string>
  <key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>
PLIST
    echo "built $APP"
fi

ls -l dist
