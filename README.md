# 404 Connect

Native mobile-to-desktop connectivity subsystem for **404OS**.

404 Connect provides a modular, UI-independent Rust daemon (`404-connectd`) implementing device identity, LAN/mDNS discovery, mutual TLS 1.3 transport, QR-based cryptographic pairing, SQLite trust persistence, plugin dispatch, and a D-Bus control API (`org._404OS.Connect`).

## Workspace Layout

```text
404Connect/
├── Cargo.toml
├── crates/
│   ├── connect-daemon/       # Binary entrypoint (404-connectd), CLI, systemd readiness & signals
│   ├── connect-core/         # Daemon orchestrator, TCP/mTLS transport, plugin manager, events
│   ├── connect-protocol/     # Versioned JSON packet envelope, validation, binary frame header
│   ├── connect-discovery/    # UDP LAN discovery & mDNS/DNS-SD advertisement/browsing
│   ├── connect-security/     # XDG identity, ECDSA P-256 keys, mTLS verifiers, QR pairing, SQLite trust store
│   ├── connect-device/       # Central thread-safe device registry & capability tracking
│   └── connect-ipc/          # D-Bus service (org._404OS.Connect @ /org/404OS/Connect)
├── config/                   # Example TOML configuration
├── packaging/systemd/        # systemd user service & D-Bus activation template
├── tests/                    # Workspace integration tests (including two-instance tests)
└── docs/                     # Architecture, D-Bus API, protocol, and installation docs
```

## Quick Start

```bash
cargo build --workspace
cargo test --workspace
```

For detailed setup, systemd installation, and two-instance testing instructions, see [docs/installation.md](docs/installation.md) and [docs/architecture.md](docs/architecture.md).
# 404Connect
