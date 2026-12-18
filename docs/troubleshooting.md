# 404 Connect — Troubleshooting Guide

## Daemon / D-Bus Issues
- **Desktop UI shows "Daemon Offline"**: Verify `404-connectd` is running (`systemctl --user status 404-connectd.service`) and `DBUS_SESSION_BUS_ADDRESS` is set. Test manually via:
  ```bash
  gdbus call --session --dest org._404OS.Connect --object-path /org/404OS/Connect --method org._404OS.Connect.Manager.GetConnectionStatus
  ```
- **D-Bus Restart Recovery**: Both `404-connect-tray` and `404-connect-mpris` watch `NameOwnerChanged` and automatically resynchronize when `404-connectd` restarts.

## Discovery & TLS Errors
- **Phone not visible over Wi-Fi**: Some guest/VPN networks block mDNS (`5353/udp`) and multicast (`239.255.40.40:17160`). Use **Create Pairing QR** on desktop and scan with the Android app's **Pair** tab for direct IP/TCP mTLS connection.
- **Fingerprint Mismatch**: If an installation was wiped or keys regenerated on one side, click **Revoke Pairing** on both desktop and Android, then re-pair via QR.

## KDE Plasma 6 / Dolphin / MPRIS2
- **Dolphin "Send to 404 Connect Device" missing**: Rebuild KDE menu cache with `kbuildsycoca6` and confirm `404connect-send-to-device.desktop` is in `~/.local/share/kio/servicemenus/` or `/usr/share/kio/servicemenus/`.
- **Media player absent in Plasma Media Controls**: `404-connect-mpris` intentionally claims `org.mpris.MediaPlayer2._404Connect` **only** while Android reports an active `MediaSession` (requires Notification Access granted to 404 Connect on Android).

## Camera, Screen Mirror & Remote Input
- **No `/dev/video*` node detected**: `ProbeVirtualCamera` checks PipeWire and `/dev/video*`. Even without `v4l2loopback` loaded, 404 Connect still decodes and displays the live `404S` MJPEG stream inside the **Camera** and **Screen Mirroring** pages of `404-connect-ui`.
- **Android Remote Input gestures do not execute**: Confirm both (1) `Allow explicit remote input consent requests` in Android Continuity settings, (2) Accessibility permission for **404 Connect Authorized Remote Input** in Android Settings, and (3) an active unexpired consent session.
