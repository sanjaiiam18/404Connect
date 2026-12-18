#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
SYSTEMD_USER_DIR="${HOME}/.config/systemd/user"
DBUS_SERVICE_DIR="${HOME}/.local/share/dbus-1/services"
SERVICEMENU_DIR="${HOME}/.local/share/kio/servicemenus"
APPS_DIR="${HOME}/.local/share/applications"
AUTOSTART_DIR="${HOME}/.config/autostart"
PLASMOID_DIR="${HOME}/.local/share/plasma/plasmoids/org._404OS.Connect"

mkdir -p "$BIN_DIR" "$SYSTEMD_USER_DIR" "$DBUS_SERVICE_DIR" \
  "$SERVICEMENU_DIR" "$APPS_DIR" "$AUTOSTART_DIR" "$PLASMOID_DIR"

cargo build --release --manifest-path "$ROOT_DIR/Cargo.toml" -p connect-daemon -p connect-mpris
cmake -S "$ROOT_DIR/desktop" -B "$ROOT_DIR/desktop/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$ROOT_DIR/desktop/build" -j"$(nproc)"

install -m755 "$ROOT_DIR/target/release/404-connectd" "$BIN_DIR/404-connectd"
install -m755 "$ROOT_DIR/target/release/404-connect-mpris" "$BIN_DIR/404-connect-mpris"
install -m755 "$ROOT_DIR/desktop/build/404-connect-ui" "$BIN_DIR/404-connect-ui"
install -m755 "$ROOT_DIR/desktop/build/404-connect-tray" "$BIN_DIR/404-connect-tray"
install -m755 "$ROOT_DIR/desktop/build/404-connect-send" "$BIN_DIR/404-connect-send"

sed "s|/usr/bin/404-connectd|$BIN_DIR/404-connectd|g" \
  "$ROOT_DIR/packaging/systemd/404-connectd.service" > "$SYSTEMD_USER_DIR/404-connectd.service"
sed "s|/usr/bin/404-connectd|$BIN_DIR/404-connectd|g" \
  "$ROOT_DIR/packaging/dbus/org._404OS.Connect.service" > "$DBUS_SERVICE_DIR/org._404OS.Connect.service"

sed "s|404-connect-send|$BIN_DIR/404-connect-send|g" \
  "$ROOT_DIR/kde/dolphin/404connect-send-to-device.desktop" > "$SERVICEMENU_DIR/404connect-send-to-device.desktop"
chmod +x "$SERVICEMENU_DIR/404connect-send-to-device.desktop"

sed "s|404-connect-ui|$BIN_DIR/404-connect-ui|g" \
  "$ROOT_DIR/packaging/desktop/404-connect.desktop" > "$APPS_DIR/404-connect.desktop"
sed "s|404-connect-tray|$BIN_DIR/404-connect-tray|g" \
  "$ROOT_DIR/packaging/desktop/404-connect-tray.desktop" > "$AUTOSTART_DIR/404-connect-tray.desktop"

cp -r "$ROOT_DIR/kde/plasma/plasmoid/org._404OS.Connect/"* "$PLASMOID_DIR/"

if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 >/dev/null 2>&1 || true
fi

echo "Installed user-local 404 Connect to $BIN_DIR and ~/.local/share"
echo "Start daemon: systemctl --user daemon-reload && systemctl --user enable --now 404-connectd.service"
