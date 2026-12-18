# 404 Connect D-Bus API Reference

Service Name: `org._404OS.Connect`  
Object Path: `/org/404OS/Connect`  
Interface: `org._404OS.Connect.Manager`

## Device Management & Pairing
- `GetDevices() -> a(ssssbss)` (`device_id`, `device_name`, `device_type`, `protocol_version`, `paired`, `last_address`, `connection_state`)
- `DiscoverDevices() -> ()`
- `CreatePairingQr() -> s`
- `PairWithQr(qr_uri: s) -> s`
- `PairDevice(device_id: s, code: s) -> s`
- `RejectPairing(device_id: s, reason: s) -> ()`
- `UnpairDevice(device_id: s) -> ()`
- `ConnectDevice(device_id: s) -> ()` — Connects to a paired device by ID using its stored peer address.
- `DisconnectDevice(device_id: s) -> ()` — Gracefully closes an active peer transport session and clears transient media state.
- `GetConnectionStatus() -> (sssbbqqasb)` / daemon status tuple (`device_id`, `device_name`, `cert_fingerprint`, `tcp_port`, `udp_port`, `connected_devices`, `paired_devices`, `enabled_plugins`)

## Plugins & Per-Device Preferences
- `ListPlugins() -> a(ssbb)`
- `EnablePlugin(plugin_name: s) -> ()`
- `DisablePlugin(plugin_name: s) -> ()`
- `GetSyncPreferences(device_id: s) -> (sbubssbbbasb)`
- `SetSyncPreferences(prefs: (sbubssbbbasb)) -> ()`

Supported plugins: `clipboard`, `file_transfer`, `notifications`, `battery`, `media`.

## Universal Clipboard
- `PushClipboard(device_id: s, text: s) -> s`
- `RequestClipboardSync(device_id: s) -> ()`

## Wireless File Transfer
- `SendFiles(device_id: s, file_paths: as) -> as`
- `PauseTransfer(transfer_id: s) -> ()`
- `ResumeTransfer(transfer_id: s) -> ()`
- `CancelTransfer(transfer_id: s, reason: s) -> ()`
- `ListTransfers(limit: u) -> a(ssssssttsbs)`

## Notifications & Device Status
- `DismissNotification(device_id: s, notification_id: s) -> ()`
- `ListNotifications(limit: u) -> a(ssssssxsbs)`
- `RequestDeviceStatus(device_id: s) -> ()`
- `ListDeviceStatuses() -> a(sbqbsxqbi)`
- `ListSyncEvents(limit: u) -> a(ssssxsss)`

## Media Session Control & Continuity (Phases 4–5)
- `GetMediaState(device_id: s) -> (sbssssstttbbbb)`  
  Fields: `device_id`, `supported`, `player_name`, `title`, `artist`, `album`, `playback_state`, `position_ms`, `duration_ms`, `can_play`, `can_pause`, `can_next`, `can_previous`
- `GetMediaVolumeState(device_id: s) -> (bi)` (`can_adjust_volume`, `volume_percent`)
- `SendMediaControl(device_id: s, action: s) -> ()` (`"play"`, `"pause"`, `"next"`, `"previous"`, `"stop"`)
- `SendMediaVolume(device_id: s, action: s, value: i) -> ()` (`"volume_up"`, `"volume_down"`, `"volume_set"`)
- `RequestMediaState(device_id: s) -> ()`
- `RenameDevice(device_id: s, new_name: s) -> ()`
- `GetClipboardHistoryEnabled() -> b` / `SetClipboardHistoryEnabled(enabled: b) -> ()`
- `ListClipboardHistory() -> a(ssx)` / `ClearClipboardHistory() -> ()`
- `ShareUrl(device_id: s, url: s, title: s) -> s` / `ListSharedUrls(limit: u) -> a(sssssbx)`
- `ListTelephonyEvents(limit: u) -> a(sssssbx)`
- `StartCameraStream(device_id: s, facing: s, width: q, height: q, fps: y, quality: y) -> s`
- `StopCameraStream(device_id: s, stream_id: s) -> ()`
- `StartScreenMirror(device_id: s, width: q, height: q, fps: y, quality: y) -> s`
- `StopScreenMirror(device_id: s, stream_id: s) -> ()`
- `ListStreamingSessions() -> a(sssqqytdub)`
- `GetLatestStreamFrame(stream_id: s) -> (qtqqtay)` (`seq`, `width`, `height`, `latency_ms`, `measured_fps`, `jpeg_bytes`)
- `ProbeVirtualCamera() -> (bas)` (`pipewire_available`, `v4l2_devices`)
- `RequestRemoteInput(device_id: s, reason: s, ttl_secs: t) -> s`
- `SendRemoteInput(device_id: s, session_id: s, kind: s, x_norm: d, y_norm: d, dx: d, dy: d, text: s, key_code: s) -> ()`
- `StopRemoteInput(device_id: s, session_id: s, reason: s) -> ()`
- `GetRemoteInputState(device_id: s) -> (ssbxs)`

## Signals
- `DeviceDiscovered(device_id: s, device_name: s, address: s)`
- `DeviceConnected(device_id: s, device_name: s)`
- `DeviceDisconnected(device_id: s, reason: s)`
- `PairingRequested(device_id: s, device_name: s, code: s)`
- `TransferStarted(transfer_id: s, device_id: s, file_name: s, total_bytes: t)`
- `TransferProgress(transfer_id: s, device_id: s, bytes_transferred: t, total_bytes: t, state: s)`
- `TransferCompleted(transfer_id: s, device_id: s, success: b)`
- `ClipboardUpdated(device_id: s, event_id: s, text: s, hash: s, origin: s)`
- `NotificationReceived(device_id: s, notification_id: s, app_name: s, package_name: s, title: s, body: s, posted_at: x, redacted: b)`
- `NotificationDismissed(device_id: s, notification_id: s, reason: s)`
- `DeviceStatusUpdated(device_id: s, online: b, battery_percent: i, charging: b, model: s, last_sync_unix: x, wifi_connected: b, signal_dbm: i)`
- `MediaStateUpdated(device_id: s, supported: b, player_name: s, title: s, artist: s, album: s, playback_state: s, position_ms: t, duration_ms: t, can_play: b, can_pause: b, can_next: b, can_previous: b)`
- `UrlReceived(device_id: s, event_id: s, url: s, title: s, require_confirmation: b)`
- `TelephonyEventReceived(device_id: s, event_id: s, kind: s, title: s, body: s, privacy_redacted: b, timestamp_unix: x)`
- `StreamingStarted(stream_id: s, device_id: s, kind: s, width: q, height: q, fps: y)`
- `StreamingStopped(stream_id: s, device_id: s, kind: s, reason: s)`
- `StreamFrameReady(stream_id: s, device_id: s, kind: s, seq: t, width: q, height: q, latency_ms: t, measured_fps: d)`
- `RemoteInputStateChanged(session_id: s, device_id: s, active: b, expires_at_unix: x, reason: s)`
