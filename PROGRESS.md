# 404 Connect — Master Project Progress Tracker

Tracks implementation progress across **404 Connect (Linux / KDE Plasma 6 / 404OS)** ([requiremets.txt](file:///home/chicken-curry/Documents/Projects/404Connect/requiremets.txt)) and **404 Connect Android** ([requirements.txt](file:///home/chicken-curry/Documents/Projects/404ConnectAndroid/requirements.txt)).

---

## Summary Status

| Phase | Scope | Linux Status | Android Status | Verification |
| --- | --- | --- | --- | --- |
| Phase 1 | Foundation (Identity, Protocol, Discovery, mTLS, SQLite/Room, D-Bus) | Complete | Complete | Rust unit/integration + Android unit/keystore/Room suites |
| Phase 2 | Desktop & Pairing UI (mDNS/UDP, QR Pairing, Qt6 & Compose UIs) | Complete | Complete | `two_instance`, `two_daemon_process`, Android `Phase3RustDaemonSyncTest` |
| Phase 3 | Core Synchronization (Clipboard, File Transfer, Notifications, Device Status) | Complete | Complete | `sync_e2e`, `Phase3RustDaemonSyncTest`, `SynchronizationEngineFeatureTests` |
| Phase 4 | KDE Plasma 6 & Android Native Integration | Complete | Complete | `dbus_phase4`, `mpris_e2e`, Plasma Tray, Dolphin menu, NotificationListener, MediaSession |
| Phase 5 | Advanced Continuity (Webcam, Screen Mirror, Browser/URL, Calls/SMS, Remote Input) | Complete | Complete | `dbus_phase5`, Android Phase 5 daemon sync test, `CameraX`, `MediaProjection`, Accessibility |
| Phase 6 | Production Release (Dark/Light themes, Device rename, SQLite v2 migrations/expiry, Docs, Packages, Release APK/AAB) | Complete | Complete | `.deb` `0.5.0-1` built; Release APK + AAB built; `DesktopUiTests` + Rust workspace passing |

---

## Detailed Checklist Against Requirements

### Phase 1–4 Baseline
- [x] Rust workspace (`connect-protocol`, `connect-security`, `connect-discovery`, `connect-device`, `connect-core`, `connect-ipc`, `connect-mpris`, `connect-daemon`)
- [x] Versioned protocol (`v1`) over mTLS 1.3 with certificate fingerprint pinning (`0600` key permissions)
- [x] mDNS/DNS-SD + UDP broadcast discovery + QR pairing URIs (`404connect://pair?data=...`)
- [x] Session D-Bus service (`org._404OS.Connect` at `/org/404OS/Connect`)
- [x] Universal Clipboard sync with loop prevention, duplicate hash checks, sensitive exclusion, size bounds
- [x] Chunked resumable `404B` file transfers with SHA-256 verification, path traversal prevention, disk-space checks, atomic finalization
- [x] Android `NotificationListenerService` + KDE `org.freedesktop.Notifications` bridge with redaction, app filtering, quiet mode, dismissal sync
- [x] Battery, charging, Wi-Fi signal, model, and last-sync telemetry
- [x] Plasma 6 system tray (`404-connect-tray`), Plasma 6 applet (`org._404OS.Connect`), Dolphin right-click sender (`404-connect-send`), MPRIS2 adapter (`404-connect-mpris`)

### Phase 5 — Advanced Continuity
- [x] Shared Phase 5 control packets (`browser.url.share`, `telephony.call.event`, `telephony.sms.event`, `stream.start`/`stop`/`status`, `remote.input.*`) & volume actions in Rust and Kotlin
- [x] Binary `404S` media/screen frame transport (`MediaStreamHeader` + `MediaFrameHeader`) over pinned mTLS 1.3 sockets
- [x] Android `Sharesheet` (`ACTION_SEND` & `ACTION_SEND_MULTIPLE` via `PendingShareRelay`) + Browser URL sharing with explicit user confirmation before opening links
- [x] Android Call & SMS alert forwarding (`CATEGORY_CALL` / SMS notification listener bridge) + Linux `telephony_events` SQLite/D-Bus & UI table
- [x] Android Phone-as-Webcam (`CameraStreamController` via `CameraX`) + Linux live MJPEG frame receiver, latency/FPS metrics, and PipeWire/`/dev/video*` capability probe (`ProbeVirtualCamera`)
- [x] Android Screen Mirroring (`ScreenMirrorService` via explicit `MediaProjection` + Foreground Service) + Linux Qt 6 viewer with full-screen mode and quality/FPS controls
- [x] Authorized Remote Input (`RemoteInputAccessibilityService` optional + explicit TTL consent handshake + instant stop/expiry enforcement on both sides)
- [x] Linux Qt 6 desktop upgraded to all 10 navigation pages (`Overview`, `Devices`, `File Transfer`, `Clipboard`, `Notifications`, `Media & Browser`, `Camera`, `Screen Mirroring`, `Activity`, `Settings`) with drag-and-drop transfers, opt-in clipboard history + clear, and volume controls

### Phase 6 — Production Release & Polish
- [x] Persistent device rename (`RenameDevice` across SQLite `trust.db`, D-Bus, and Desktop UI)
- [x] SQLite v2 schema migrations (`schema_migrations`, `shared_urls`, `telephony_events`) & automatic old event pruning (`prune_expired_events`)
- [x] Dark & Light theme switcher (`setDarkTheme` / `Settings` Appearance selector on desktop; `ThemeMode` on Android)
- [x] Updated docs: [dbus-api.md](file:///home/chicken-curry/Documents/Projects/404Connect/docs/dbus-api.md), [kde-integration.md](file:///home/chicken-curry/Documents/Projects/404Connect/docs/kde-integration.md), [installation.md](file:///home/chicken-curry/Documents/Projects/404Connect/docs/installation.md), [security.md](file:///home/chicken-curry/Documents/Projects/404Connect/docs/security.md), [troubleshooting.md](file:///home/chicken-curry/Documents/Projects/404Connect/docs/troubleshooting.md), [release-signing.md](file:///home/chicken-curry/Documents/Projects/404ConnectAndroid/docs/release-signing.md)
- [x] Packaging updated to `0.5.0`: Debian `.deb` built (`packaging/out/404-connect_0.5.0-1_amd64.deb`), Arch/404OS `PKGBUILD` updated, Android Debug APK (`73M`), R8 Release APK (`12M`), and Release AAB (`9.0M`) built
- [ ] Physical-device manual QA pass (real phone CameraX/MediaProjection interactive UI click-through + `makepkg` execution on Arch/404OS)
