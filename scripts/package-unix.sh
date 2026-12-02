#!/usr/bin/env bash
# Package a release binary for Linux or macOS.
#
#   scripts/package-unix.sh <binary> linux-x64
#   scripts/package-unix.sh <binary> macos-universal --app
#
# Output: dist/release/mqttc-v<version>-<platform>.tar.gz|zip + .sha256
set -euo pipefail
cd "$(dirname "$0")/.."

BIN="${1:?usage: package-unix.sh <binary> <platform> [--app]}"
PLATFORM="${2:?usage: package-unix.sh <binary> <platform> [--app]}"
MAKE_APP=0
[[ "${3:-}" == "--app" ]] && MAKE_APP=1

# Take the version from the [workspace.package] section; "the first version line in the
# file" only happens to be the right one today.
VERSION="${VERSION:-$(awk '
    /^\[workspace\.package\]/ { in_section = 1; next }
    /^\[/ { in_section = 0 }
    in_section && /^version[[:space:]]*=/ { sub(/^[^"]*"/, ""); sub(/".*$/, ""); print; exit }
' Cargo.toml)}"
[[ -n "$VERSION" ]] || { echo "cannot determine version" >&2; exit 1; }
[[ -f "$BIN" ]] || { echo "missing binary: $BIN" >&2; exit 1; }

OUT="$(pwd)/dist/release"
STAGE="$OUT/stage-$PLATFORM"
rm -rf "$STAGE"
mkdir -p "$STAGE"

CONFIG="tools/bench/fixtures/mqttc.json"
README="READ-ME.txt"
cat > "$STAGE/$README" <<EOF
mqttc $VERSION - portable $PLATFORM build
$(printf '=%.0s' $(seq 1 40))

1. Extract this archive anywhere (a path with spaces is fine).
2. Run the mqttc binary (macOS: open mqttc.app).
3. Configuration and exported logs are written next to the executable:
   mqttc.json and logs/.
4. Plain extraction runs as-is: no registry entries, no required installer.

Linux runtime packages (Debian/Ubuntu): libxkbcommon0, libwayland-client0,
libx11-6, libxcb1, libfontconfig1, libfreetype6. The binary is built on
Ubuntu 22.04 and needs glibc 2.35+.

Linux desktop icon (optional): ./install.sh copies mqttc to ~/.local/bin and
installs the launcher entry plus hicolor icons, so the app shows its icon in
the menu, dock and task bar. Use PREFIX=/usr/local sudo ./install.sh for a
system-wide install, or ./install.sh --uninstall to remove it again. Without
this step the binary still runs, but the desktop shell has no icon to show.

macOS: the build is unsigned. On first launch, right-click mqttc.app ->
Open, or run: xattr -dr com.apple.quarantine mqttc.app

Source and issues: https://github.com/GordonWen/mqttc
License: MIT.
EOF

ASSET=""
if [[ "$MAKE_APP" == "1" ]]; then
    APP="$STAGE/mqttc.app"
    mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
    cp "$BIN" "$APP/Contents/MacOS/mqttc"
    chmod +x "$APP/Contents/MacOS/mqttc"
    cp "$CONFIG" "$APP/Contents/MacOS/mqttc.json"
    cp "$STAGE/$README" "$APP/Contents/Resources/READ-ME.txt"
    cp assets/icon.png "$APP/Contents/Resources/icon.png"
    cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>mqttc</string>
  <key>CFBundleDisplayName</key><string>mqttc</string>
  <key>CFBundleIdentifier</key><string>dev.mqttc.app</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleExecutable</key><string>mqttc</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>icon.png</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
    ASSET="$OUT/mqttc-v$VERSION-$PLATFORM.zip"
    rm -f "$ASSET"
    if command -v ditto >/dev/null 2>&1; then
        ditto -c -k --sequesterRsrc --keepParent "$APP" "$ASSET"
    else
        (cd "$STAGE" && zip -qry "$(basename "$ASSET")" "mqttc.app")
    fi
else
    mkdir -p "$STAGE/mqttc/share/applications" "$STAGE/mqttc/share/icons/hicolor"
    cp "$BIN" "$STAGE/mqttc/mqttc"
    chmod +x "$STAGE/mqttc/mqttc"
    cp "$CONFIG" "$STAGE/mqttc/mqttc.json"
    cp "$STAGE/$README" "$STAGE/mqttc/READ-ME.txt"
    # Desktop entry + icon theme so `./install.sh` can register the launcher;
    # the icon sizes mirror assets/icons/mqttc-<size>.png.
    cp assets/linux/mqttc.desktop "$STAGE/mqttc/share/applications/mqttc.desktop"
    for png in assets/icons/mqttc-*.png; do
        size="${png##*mqttc-}"
        size="${size%.png}"
        mkdir -p "$STAGE/mqttc/share/icons/hicolor/${size}x${size}/apps"
        cp "$png" "$STAGE/mqttc/share/icons/hicolor/${size}x${size}/apps/mqttc.png"
    done
    cp assets/linux/install.sh "$STAGE/mqttc/install.sh"
    chmod +x "$STAGE/mqttc/install.sh"
    ASSET="$OUT/mqttc-v$VERSION-$PLATFORM.tar.gz"
    rm -f "$ASSET"
    tar -czf "$ASSET" -C "$STAGE" mqttc
fi

if command -v sha256sum >/dev/null 2>&1; then
    HASH=$(sha256sum "$ASSET" | awk '{print $1}')
else
    HASH=$(shasum -a 256 "$ASSET" | awk '{print $1}')
fi
printf '%s  %s\n' "$HASH" "$(basename "$ASSET")" > "$ASSET.sha256"

echo "asset : $ASSET"
echo "sha256: $ASSET.sha256"
ls -lh "$ASSET"
