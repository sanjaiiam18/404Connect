# 404 Connect — KDE Plasma 6 Integration Architecture

404 Connect keeps `404-connectd` completely independent of KDE Plasma. All desktop and KDE Plasma 6 integrations act as standalone consumers of the session D-Bus service `org._404OS.Connect`.

## Components

1. **Plasma System Tray (`404-connect-tray` + Plasma 6 KPackage)**
   - Binary: `404-connect-tray` (`desktop/src/TrayApp.{h,cpp}`)
   - Plasmoid: `kde/plasma/plasmoid/org._404OS.Connect/`
   - Watches `org._404OS.Connect` via `QDBusServiceWatcher`, surviving daemon restarts.
   - Displays paired devices, connection state, battery percentage/charging state, quick clipboard sync toggle, Send Files launcher (`404-connect-send`), connect/disconnect actions, conditional media controls, and Open Settings (`404-connect-ui`).

2. **Dolphin Right-Click Action (`404-connect-send`)**
   - Service menu: `kde/dolphin/404connect-send-to-device.desktop` -> installed to `/usr/share/kio/servicemenus/` or `~/.local/share/kio/servicemenus/`.
   - Helper executable: `404-connect-send` (`desktop/src/send_main.cpp`, `desktop/src/PathValidator.{h,cpp}`).
   - Supports multi-file selection and directory expansion (`%F`), validates against `..` traversal and symlinks outside real paths, prompts for target device when multiple are connected, tracks live D-Bus transfer progress, and emits completion notification/banner.

3. **KDE Notification Bridge**
   - Rust presenter: `crates/connect-daemon/src/adapters/notification.rs` sends Android notifications to `org.freedesktop.Notifications` (Plasma Notification Center) and listens for `NotificationClosed` D-Bus signals to sync dismissals back to Android when allowed.
   - Respects per-device `notificationsEnabled`, `notificationShowBody` (redaction), `notificationSyncDismiss`, and `blockedPackages`.

4. **Wayland / KDE Clipboard Integration**
   - `desktop/src/MainWindow.cpp` listens to `QGuiApplication::clipboard()` and pushes/applies clipboard updates with `origin` loop-prevention and duplicate hash checks (`x-kde-passwordManagerHint` and secret patterns excluded).

5. **MPRIS2 Media Session Bridge (`404-connect-mpris`)**
   - Binary: `404-connect-mpris` (`crates/connect-mpris/src/main.rs`).
   - Exposes `org.mpris.MediaPlayer2._404Connect` on session D-Bus (`/org/mpris/MediaPlayer2`) **only** when a connected Android device reports `supported == true` and at least one playback capability (`can_play || can_pause || can_next || can_previous`).
   - Releases the MPRIS2 bus name automatically on unsupported media state, device disconnect, or daemon shutdown, and recovers when `org._404OS.Connect` restarts.

6. **Native Device Settings (`404-connect-ui` & Kirigami QML panel)**
   - `404-connect-ui` provides 7 sections: Paired Devices, Connection, Clipboard, File Transfer, Notifications, Privacy & Security, and About.
   - Complementary Kirigami QML view in `desktop/qml/SettingsPanel.qml`.
