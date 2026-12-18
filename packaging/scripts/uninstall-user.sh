#!/usr/bin/env bash
set -euo pipefail

systemctl --user stop 404-connectd.service 2>/dev/null || true
systemctl --user disable 404-connectd.service 2>/dev/null || true

rm -f \
  "${HOME}/.local/bin/404-connectd" \
  "${HOME}/.local/bin/404-connect-mpris" \
  "${HOME}/.local/bin/404-connect-ui" \
  "${HOME}/.local/bin/404-connect-tray" \
  "${HOME}/.local/bin/404-connect-send" \
  "${HOME}/.config/systemd/user/404-connectd.service" \
  "${HOME}/.local/share/dbus-1/services/org._404OS.Connect.service" \
  "${HOME}/.local/share/kio/servicemenus/404connect-send-to-device.desktop" \
  "${HOME}/.local/share/applications/404-connect.desktop" \
  "${HOME}/.config/autostart/404-connect-tray.desktop"
rm -rf "${HOME}/.local/share/plasma/plasmoids/org._404OS.Connect"

if command -v kbuildsycoca6 >/dev/null 2>&1; then
  kbuildsycoca6 >/dev/null 2>&1 || true
fi

echo "Removed user-local 404 Connect installation."
