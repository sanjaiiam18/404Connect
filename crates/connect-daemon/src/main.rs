use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;

use anyhow::Context;
use clap::{Parser, ValueEnum};
use connect_core::{ConnectEngine, CoreConfig, DEFAULT_TCP_PORT, DEFAULT_UDP_PORT};
use connect_ipc::{start_dbus_service, DEFAULT_DBUS_SERVICE};
use connect_protocol::DeviceType;
use connect_security::XdgPaths;
use serde::Deserialize;
use tokio::sync::watch;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LogFormat {
    Pretty,
    Json,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliDeviceType {
    Desktop,
    Laptop,
    Phone,
    Tablet,
    Unknown,
}

impl From<CliDeviceType> for DeviceType {
    fn from(v: CliDeviceType) -> Self {
        match v {
            CliDeviceType::Desktop => DeviceType::Desktop,
            CliDeviceType::Laptop => DeviceType::Laptop,
            CliDeviceType::Phone => DeviceType::Phone,
            CliDeviceType::Tablet => DeviceType::Tablet,
            CliDeviceType::Unknown => DeviceType::Unknown,
        }
    }
}

#[derive(Debug, Parser)]
#[command(
    name = "404-connectd",
    version,
    about = "404 Connect — Native connectivity daemon for 404OS"
)]
struct Cli {
    /// Path to TOML configuration file (defaults to XDG config dir if present).
    #[arg(long, env = "CONNECT_CONFIG")]
    config: Option<PathBuf>,

    /// Override XDG root directory (for isolated multi-instance testing).
    #[arg(long, env = "CONNECT_DATA_ROOT")]
    data_root: Option<PathBuf>,

    /// Override device display name.
    #[arg(long, env = "CONNECT_DEVICE_NAME")]
    device_name: Option<String>,

    /// Device form factor.
    #[arg(long, value_enum)]
    device_type: Option<CliDeviceType>,

    /// TCP port for mTLS control connections (0 = ephemeral).
    #[arg(long)]
    tcp_port: Option<u16>,

    /// UDP port for LAN discovery (0 = ephemeral).
    #[arg(long)]
    udp_port: Option<u16>,

    /// Bind IP address for TCP/UDP sockets.
    #[arg(long)]
    bind_ip: Option<IpAddr>,

    /// Additional UDP discovery targets (useful for two-instance localhost testing).
    #[arg(long = "peer-udp-target")]
    peer_udp_targets: Vec<SocketAddr>,

    /// Disable mDNS/DNS-SD advertisement and browsing.
    #[arg(long)]
    no_mdns: bool,

    /// Disable UDP multicast group membership.
    #[arg(long)]
    no_multicast: bool,

    /// Custom D-Bus service name (defaults to org._404OS.Connect).
    #[arg(long, default_value = DEFAULT_DBUS_SERVICE)]
    dbus_name: String,

    /// Disable D-Bus registration (for headless socket-only test runs).
    #[arg(long)]
    no_dbus: bool,

    /// Enable single-host test mode (binds 127.0.0.1 and disables multicast/mDNS).
    #[arg(long)]
    test_mode: bool,

    /// Force in-memory clipboard/notification sync adapters (enabled automatically in --test-mode unless --live-sync is set).
    #[arg(long)]
    memory_sync: bool,

    /// Keep live desktop clipboard/notification adapters active even in --test-mode.
    #[arg(long)]
    live_sync: bool,

    /// Structured logging format.
    #[arg(long, value_enum, default_value_t = LogFormat::Pretty)]
    log_format: LogFormat,
}

#[derive(Debug, Default, Deserialize)]
struct FileConfig {
    device_name: Option<String>,
    device_type: Option<DeviceType>,
    tcp_port: Option<u16>,
    udp_port: Option<u16>,
    bind_ip: Option<IpAddr>,
    enable_mdns: Option<bool>,
    enable_multicast: Option<bool>,
    discovery_interval_secs: Option<u64>,
    discovery_ttl_secs: Option<u64>,
    heartbeat_interval_secs: Option<u64>,
    connection_timeout_secs: Option<u64>,
    reconnect_interval_secs: Option<u64>,
    enabled_plugins: Option<Vec<String>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    init_logging(cli.log_format);

    let xdg_paths = match &cli.data_root {
        Some(root) => XdgPaths::from_root(root),
        None => XdgPaths::resolve().context("failed to resolve XDG paths")?,
    };
    xdg_paths.ensure_dirs()?;

    let cfg_path = cli
        .config
        .clone()
        .unwrap_or_else(|| xdg_paths.config_file_path());
    let file_cfg: FileConfig = if cfg_path.exists() {
        let raw = fs::read_to_string(&cfg_path)
            .with_context(|| format!("failed to read config file {}", cfg_path.display()))?;
        toml::from_str(&raw)
            .with_context(|| format!("invalid TOML in {}", cfg_path.display()))?
    } else {
        FileConfig::default()
    };

    let mut core_cfg = CoreConfig {
        paths: Some(xdg_paths),
        ..CoreConfig::default()
    };

    if let Some(name) = cli.device_name.or(file_cfg.device_name) {
        core_cfg.device_name = Some(name);
    }
    if let Some(dt) = cli.device_type.map(DeviceType::from).or(file_cfg.device_type) {
        core_cfg.device_type = dt;
    }

    let default_ip = if cli.test_mode {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    } else {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    };
    let bind_ip = cli.bind_ip.or(file_cfg.bind_ip).unwrap_or(default_ip);
    let tcp_port = cli.tcp_port.or(file_cfg.tcp_port).unwrap_or(DEFAULT_TCP_PORT);
    let udp_port = cli.udp_port.or(file_cfg.udp_port).unwrap_or(DEFAULT_UDP_PORT);

    core_cfg.tcp_bind_addr = SocketAddr::new(bind_ip, tcp_port);
    core_cfg.udp_bind_addr = SocketAddr::new(bind_ip, udp_port);
    core_cfg.enable_mdns = !cli.no_mdns && !cli.test_mode && file_cfg.enable_mdns.unwrap_or(true);
    core_cfg.enable_multicast =
        !cli.no_multicast && !cli.test_mode && file_cfg.enable_multicast.unwrap_or(true);
    core_cfg.discovery_extra_targets = cli.peer_udp_targets;
    core_cfg.use_memory_sync_adapters = (cli.test_mode || cli.memory_sync) && !cli.live_sync;

    if let Some(v) = file_cfg.discovery_interval_secs {
        core_cfg.discovery_interval_secs = v;
    }
    if let Some(v) = file_cfg.discovery_ttl_secs {
        core_cfg.discovery_ttl_secs = v;
    }
    if let Some(v) = file_cfg.heartbeat_interval_secs {
        core_cfg.heartbeat_interval_secs = v;
    }
    if let Some(v) = file_cfg.connection_timeout_secs {
        core_cfg.connection_timeout_secs = v;
    }
    if let Some(v) = file_cfg.reconnect_interval_secs {
        core_cfg.reconnect_interval_secs = v;
    }
    if let Some(plugins) = file_cfg.enabled_plugins {
        core_cfg.enabled_plugins = plugins;
    }

    let engine = ConnectEngine::start(core_cfg)
        .await
        .context("failed to start 404 Connect core engine")?;

    let (sd_tx, sd_rx) = watch::channel(false);
    let _dbus_conn = if !cli.no_dbus {
        match start_dbus_service(engine.clone(), &cli.dbus_name, sd_rx).await {
            Ok(conn) => Some(conn),
            Err(e) => {
                warn!("failed to start D-Bus service '{}': {e}", cli.dbus_name);
                return Err(e.into());
            }
        }
    } else {
        info!("D-Bus service disabled via --no-dbus");
        None
    };

    sd_notify("READY=1");
    info!(
        device_id = %engine.identity().device_id(),
        tcp_port = engine.tcp_port(),
        udp_port = engine.udp_port(),
        "404-connectd ready"
    );

    wait_for_shutdown_signal().await;

    sd_notify("STOPPING=1");
    info!("shutdown signal received, stopping 404-connectd");
    let _ = sd_tx.send(true);
    engine.shutdown().await;
    Ok(())
}

fn init_logging(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    match format {
        LogFormat::Pretty => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .with_target(true)
                .init();
        }
        LogFormat::Json => {
            tracing_subscriber::fmt()
                .with_env_filter(filter)
                .json()
                .init();
        }
    }
}

async fn wait_for_shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{signal, SignalKind};
        if let Ok(mut sigterm) = signal(SignalKind::terminate()) {
            sigterm.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

/// Minimal systemd sd_notify implementation over `NOTIFY_SOCKET` without C dependencies.
fn sd_notify(state: &str) {
    #[cfg(unix)]
    if let Ok(socket_path) = std::env::var("NOTIFY_SOCKET") {
        if let Ok(sock) = std::os::unix::net::UnixDatagram::unbound() {
            let _ = sock.send_to(state.as_bytes(), socket_path);
        }
    }
}
