use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use connect_protocol::DeviceType;
use connect_security::XdgPaths;
use serde::{Deserialize, Serialize};

/// Default TCP port used for 404 Connect mTLS control connections.
pub const DEFAULT_TCP_PORT: u16 = 17161;

/// Default UDP port used for 404 Connect LAN discovery.
pub const DEFAULT_UDP_PORT: u16 = 17160;

/// Runtime configuration for the 404 Connect core engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoreConfig {
    pub device_name: Option<String>,
    pub device_type: DeviceType,
    pub tcp_bind_addr: SocketAddr,
    pub udp_bind_addr: SocketAddr,
    pub enable_mdns: bool,
    pub enable_multicast: bool,
    pub discovery_extra_targets: Vec<SocketAddr>,
    pub discovery_interval_secs: u64,
    pub discovery_ttl_secs: u64,
    pub heartbeat_interval_secs: u64,
    pub connection_timeout_secs: u64,
    pub reconnect_interval_secs: u64,
    pub enabled_plugins: Vec<String>,
    /// Use in-memory clipboard/notification adapters (recommended for headless tests).
    #[serde(default)]
    pub use_memory_sync_adapters: bool,
    #[serde(skip)]
    pub paths: Option<XdgPaths>,
}

impl Default for CoreConfig {
    fn default() -> Self {
        Self {
            device_name: None,
            device_type: DeviceType::Desktop,
            tcp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEFAULT_TCP_PORT),
            udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEFAULT_UDP_PORT),
            enable_mdns: true,
            enable_multicast: true,
            discovery_extra_targets: Vec::new(),
            discovery_interval_secs: 5,
            discovery_ttl_secs: 30,
            heartbeat_interval_secs: 15,
            connection_timeout_secs: 10,
            reconnect_interval_secs: 5,
            enabled_plugins: vec![
                "clipboard".into(),
                "notifications".into(),
                "file_transfer".into(),
                "battery".into(),
                "media".into(),
                "browser".into(),
                "telephony".into(),
                "camera".into(),
                "screen_mirror".into(),
                "remote_input".into(),
            ],
            use_memory_sync_adapters: false,
            paths: None,
        }
    }
}
