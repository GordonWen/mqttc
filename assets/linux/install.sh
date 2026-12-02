#!/usr/bin/env bash
# Register mqttc with the desktop shell: application menu, dock icon and
# window icon matching.
#
#   ./install.sh                            # per-user, under ~/.local
#   PREFIX=/usr/local sudo ./install.sh     # system-wide
#   ./install.sh --uninstall                # remove launcher and icons
#
# The portable copy keeps working without this step; installing only adds the
# launcher entry and the hicolor icon theme. The config (mqttc.json) and logs/
# stay next to the executable, so they are never written into the home
# directory by the app itself.
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"

uninstall() {
    find "$PREFIX/share/icons/hicolor" -path '*/apps/mqttc.png' -delete 2>/dev/null || true
    rm -f "$PREFIX/share/applications/mqttc.desktop"
    rm -f "$PREFIX/bin/mqttc"
    echo "removed mqttc from $PREFIX (mqttc.json and logs/ were left untouched)"
}

if [[ "${1:-}" == "--uninstall" ]]; then
    uninstall
    exit 0
fi

if [[ ! -f "$here/mqttc" ]]; then
    echo "install.sh must sit next to the mqttc binary" >&2
    exit 1
fi

install -Dm755 "$here/mqttc" "$PREFIX/bin/mqttc"
if [[ ! -e "$PREFIX/bin/mqttc.json" ]]; then
    install -Dm644 "$here/mqttc.json" "$PREFIX/bin/mqttc.json"
fi
install -Dm644 "$here/share/applications/mqttc.desktop" \
    "$PREFIX/share/applications/mqttc.desktop"
while IFS= read -r -d '' png; do
    size="$(basename "$(dirname "$(dirname "$png")")")"
    install -Dm644 "$png" "$PREFIX/share/icons/hicolor/$size/apps/mqttc.png"
done < <(find "$here/share/icons/hicolor" -name mqttc.png -print0)

command -v update-desktop-database >/dev/null 2>&1 &&
    update-desktop-database "$PREFIX/share/applications" >/dev/null 2>&1 || true
command -v gtk-update-icon-cache >/dev/null 2>&1 &&
    gtk-update-icon-cache -q "$PREFIX/share/icons/hicolor" >/dev/null 2>&1 || true

echo "installed mqttc to $PREFIX"
case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *) echo "add $PREFIX/bin to PATH to launch mqttc from a terminal" ;;
esac
