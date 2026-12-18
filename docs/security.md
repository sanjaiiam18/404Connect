# 404 Connect — Security Architecture & Audit Summary

## Cryptographic Identity & Mutual TLS
- **Device Identity**: Ed25519 keypair and self-signed X.509 device certificate generated locally in XDG data directory (`~/.local/share/404-connect/identity/`). Private key files are set to mode `0600` and never stored inside plain SQLite tables or logged.
- **Transport**: All control packets (`PROTOCOL_VERSION = 1`), file streams (`404B`), and camera/screen streams (`404S`) run exclusively over mutual TLS 1.3 (`rustls` on Linux, `SSLSocketFactory` pinned `TrustManager` on Android).
- **Trust Store**: Peer device SHA-256 certificate fingerprints are persisted in `trust.db` (`0600`). Unknown or revoked devices are rejected during handshake and packet validation (`allowed_unpaired()` permits only `DeviceIdentity`, `DevicePairRequest`, `DevicePairAccept`, `DevicePairReject`, `DeviceDisconnect`).

## Protocol & Payload Guards
- **Control Packet Cap**: Single JSON packets are hard-bounded to `MAX_PACKET_BYTES = 64 KiB`; timestamps outside `MAX_CLOCK_SKEW_SECS = 300s` are rejected.
- **No Binary-in-JSON**: Raw file data uses `404B` binary streams with SHA-256 verification before atomic file placement; live camera/screen frames use `404S` streams capped at `MAX_MEDIA_FRAME_BYTES = 4 MiB`.
- **No Arbitrary Execution**: Zero remote command or shell execution packets exist; received files never execute automatically.
- **Path Traversal Prevention**: Incoming filenames pass `is_safe_filename` + canonical download-root checks; Dolphin sender ([PathValidator.cpp](file:///home/chicken-curry/Documents/Projects/404Connect/desktop/src/PathValidator.cpp)) canonicalizes local paths and rejects `..` traversal.

## Privacy & Explicit Consent Guarantees
- **Clipboard**: Opt-in history disabled by default (`clipboard_history_enabled = false`); `x-kde-passwordManagerHint` and common credential patterns are excluded; loop echoes are suppressed via `content_hash` + `source_origin`.
- **Browser URL Continuity**: Only `http://` and `https://` URLs pass validation (`javascript:`, `file:`, `data:` rejected); opening links always requires explicit user confirmation.
- **Camera, Screen Mirror, & Remote Input**: Neither Linux nor Android may silently activate `CameraX`, `MediaProjection`, or Accessibility gestures. Remote input sessions require explicit user consent with a strict TTL (`10..=1800s`), instant emergency termination on both ends, and automatic revocation on disconnect.
