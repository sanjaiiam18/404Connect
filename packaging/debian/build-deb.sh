#!/usr/bin/env bash
set -euo pipefail

# Non-destructive Debian/Kali .deb builder staging into packaging/out/ only.
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="$ROOT_DIR/packaging/out"
ARCH="$(dpkg --print-architecture 2>/dev/null || echo amd64)"
VERSION="0.5.0-1"
PKG_NAME="404-connect_${VERSION}_${ARCH}.deb"
STAGE="$OUT_DIR/404-connect_${VERSION}_${ARCH}"

rm -rf "$STAGE"
mkdir -p "$STAGE/DEBIAN" \
  "$STAGE/usr/bin" \
  "$STAGE/usr/lib/systemd/user" \
  "$STAGE/usr/share/dbus-1/services" \
  "$STAGE/usr/share/kio/servicemenus" \
  "$STAGE/usr/share/applications" \
  "$STAGE/etc/xdg/autostart" \
  "$STAGE/usr/share/plasma/plasmoids/org._404OS.Connect"

cat > "$STAGE/DEBIAN/control" <<EOF
Package: 404-connect
Version: $VERSION
Section: net
Priority: optional
Architecture: $ARCH
Maintainer: 404OS Contributors <dev@404os.org>
Depends: qt6-base-dev | libqt6widgets6, dbus, sqlite3
Recommends: plasma-desktop, dolphin
Description: 404 Connect Android-to-Linux synchronization ecosystem
 Rust synchronization daemon, MPRIS2 bridge, Plasma 6 tray, Dolphin integration, and Qt 6 settings UI.
EOF

cargo build --release -p connect-daemon -p connect-mpris --manifest-path "$ROOT_DIR/Cargo.toml"
cmake -S "$ROOT_DIR/desktop" -B "$ROOT_DIR/desktop/build" -DCMAKE_BUILD_TYPE=Release
cmake --build "$ROOT_DIR/desktop/build" -j"$(nproc)"

install -m755 "$ROOT_DIR/target/release/404-connectd" "$STAGE/usr/bin/404-connectd"
install -m755 "$ROOT_DIR/target/release/404-connect-mpris" "$STAGE/usr/bin/404-connect-mpris"
install -m755 "$ROOT_DIR/desktop/build/404-connect-ui" "$STAGE/usr/bin/404-connect-ui"
install -m755 "$ROOT_DIR/desktop/build/404-connect-tray" "$STAGE/usr/bin/404-connect-tray"
install -m755 "$ROOT_DIR/desktop/build/404-connect-send" "$STAGE/usr/bin/404-connect-send"
install -m644 "$ROOT_DIR/packaging/systemd/404-connectd.service" "$STAGE/usr/lib/systemd/user/404-connectd.service"
install -m644 "$ROOT_DIR/packaging/dbus/org._404OS.Connect.service" "$STAGE/usr/share/dbus-1/services/org._404OS.Connect.service"
install -m755 "$ROOT_DIR/kde/dolphin/404connect-send-to-device.desktop" "$STAGE/usr/share/kio/servicemenus/404connect-send-to-device.desktop"
install -m644 "$ROOT_DIR/packaging/desktop/404-connect.desktop" "$STAGE/usr/share/applications/404-connect.desktop"
install -m644 "$ROOT_DIR/packaging/desktop/404-connect-tray.desktop" "$STAGE/etc/xdg/autostart/404-connect-tray.desktop"
cp -r "$ROOT_DIR/kde/plasma/plasmoid/org._404OS.Connect/"* "$STAGE/usr/share/plasma/plasmoids/org._404OS.Connect/"

dpkg-deb --build "$STAGE" "$OUT_DIR/$PKG_NAME"
echo "Built $OUT_DIR/$PKG_NAME"
