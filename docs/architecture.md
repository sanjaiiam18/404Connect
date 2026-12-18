# 404 Connect — Phase 1 Architecture

## Overview

404 Connect is the native connectivity subsystem for 404OS, designed as a strict three-layer architecture so that the communication engine remains completely independent of the desktop UI (KDE Plasma / Qt 6 / future 404OS shells).

```text
┌──────────────────────────────────────────────────────────┐
│                Desktop / CLI / System Clients            │
│       (KDE Plasma, Qt 6 + QML, busctl / gdbus)           │
└───────────────────────────┬──────────────────────────────┘
                            │ D-Bus (org._404OS.Connect)
┌───────────────────────────▼──────────────────────────────┐
│                     connect-ipc                          │
│     D-Bus interface & CoreEvent -> Signal forwarder      │
└───────────────────────────┬──────────────────────────────┘
                            │
┌───────────────────────────▼──────────────────────────────┐
│                     connect-core                         │
│   ConnectEngine, mTLS Sessions, PluginManager, Config    │
├───────────────┬───────────────────┬──────────────────────┤
│connect-device │ connect-discovery │  connect-security    │
│DeviceRegistry │ UDP LAN + mDNS    │ Identity, mTLS 1.3,  │
│               │                   │ QR Pairing, SQLite   │
└───────────────┴───────────────────┴──────────────────────┘
                            │
                connect-protocol (JSON + 404B streams)
```

## Crate Responsibilities

- **`connect-protocol`**: Versioned JSON control packet envelope (`Packet`, `PacketType`), strict payload/timestamp/size validation, and 32-byte `BinaryStreamHeader` (`404B`) for out-of-band binary transfers.
- **`connect-security`**:
  - XDG-compliant directory resolution (`XdgPaths`) with isolated root override for testing.
  - Persistent ECDSA P-256 keypair (`device.key`, `0600`), self-signed X.509 certificate (`device.crt`), and UUID v4 metadata (`identity.json`). Private keys are redacted from `Debug` output and never exposed over D-Bus or logs.
  - Mutual TLS 1.3 `ServerConfig` and `ClientConfig` via `rustls` (`ring` crypto provider), enforcing valid X.509 handshake signatures and optional SHA-256 fingerprint pinning.
  - Short-lived QR pairing URI (`404connect://pair?data=...`), 32-byte CSPRNG challenges, symmetric 6-digit Short Authentication String (SAS), and ECDSA transcript signatures.
  - SQLite WAL trust store (`trust.db`, `0600`) tracking paired devices, fingerprints, `last_seen`, and explicit revocation.
- **`connect-device`**: Thread-safe `DeviceRegistry` managing simultaneous devices, connection lifecycle states, discovered addresses, capabilities, and stale-discovery expiration.
- **`connect-discovery`**: Dual UDP (subnet broadcast + multicast `239.255.40.40:17160` + explicit unicast targets) and mDNS/DNS-SD (`_404connect._tcp.local.`) discovery with self-filtering, network interface awareness (`if-addrs`), and burst deduplication.
- **`connect-core`**: `ConnectEngine` coordinating startup trust seeding, mTLS listener & outbound connections, pairing state machine, heartbeat keepalives, `PluginManager`, and `CoreEvent` broadcast channel.
- **`connect-ipc`**: `zbus` session D-Bus service decoupled from transport code.
- **`connect-daemon`**: `404-connectd` binary handling CLI flags, TOML configuration, structured logging, `sd_notify` readiness, and `SIGINT`/`SIGTERM` graceful shutdown.

## Security Model

1. **Zero Implicit Trust**: Discovery over UDP/mDNS never trusts a peer. Unpaired peers may only exchange `device.identity`, `device.pair.*`, and `device.disconnect` over TLS.
2. **Mutual TLS 1.3**: Both client and server authenticate with ECDSA P-256 certificates; claimed `device.identity.cert_fingerprint` must match the TLS peer certificate SHA-256 digest.
3. **Explicit Approval + Cryptographic Verification**: Pairing binds both certificate fingerprints and a single-use challenge into a 6-digit verification code and requires ECDSA transcript signatures plus explicit `PairDevice` approval.
4. **Revocation**: `UnpairDevice` marks the device revoked in SQLite, closes active TLS sessions, and blocks future trusted reconnection.
5. **No Remote Execution**: No shell/command execution packet types exist in the protocol.
