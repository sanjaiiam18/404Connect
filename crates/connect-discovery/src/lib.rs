pub mod error;
pub mod mdns;
pub mod udp;

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use connect_protocol::{IdentityPayload, Packet, PacketType, MAX_PACKET_BYTES};
use tokio::net::UdpSocket;
use tokio::sync::{mpsc, Notify};
use tokio::time;
use tracing::{debug, info, warn};

pub use error::DiscoveryError;
use mdns::MdnsHandle;
use udp::{bind_discovery_socket, discovery_targets};

/// Default UDP discovery port for 404 Connect.
pub const DEFAULT_DISCOVERY_UDP_PORT: u16 = 17160;

/// Origin of a discovery event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoverySource {
    Udp,
    Mdns,
}

/// Validated peer identity and reachable TCP socket address discovered on the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredPeer {
    pub identity: IdentityPayload,
    pub addr: SocketAddr,
    pub source: DiscoverySource,
}

/// Configuration for the discovery engine.
#[derive(Debug, Clone)]
pub struct DiscoveryConfig {
    pub udp_bind_addr: SocketAddr,
    pub enable_mdns: bool,
    pub enable_multicast: bool,
    pub announce_interval: Duration,
    pub dedupe_window: Duration,
    pub extra_targets: Vec<SocketAddr>,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            udp_bind_addr: SocketAddr::new(
                IpAddr::V4(Ipv4Addr::UNSPECIFIED),
                DEFAULT_DISCOVERY_UDP_PORT,
            ),
            enable_mdns: true,
            enable_multicast: true,
            announce_interval: Duration::from_secs(5),
            dedupe_window: Duration::from_secs(2),
            extra_targets: Vec::new(),
        }
    }
}

/// Handle returned by [`DiscoveryService::start`] to trigger active probes and clean shutdown.
#[derive(Clone)]
pub struct DiscoveryHandle {
    trigger: Arc<Notify>,
    local_port: u16,
}

impl DiscoveryHandle {
    /// Immediately broadcast a discovery announcement probe across all interfaces/targets.
    pub fn trigger_probe(&self) {
        self.trigger.notify_one();
    }

    pub fn local_udp_port(&self) -> u16 {
        self.local_port
    }
}

/// Discovery service orchestrating UDP LAN broadcasts/unicast probes and mDNS advertisement.
pub struct DiscoveryService;

impl DiscoveryService {
    pub async fn start(
        config: DiscoveryConfig,
        local_identity: IdentityPayload,
        peer_tx: mpsc::Sender<DiscoveredPeer>,
        mut shutdown_rx: tokio::sync::watch::Receiver<bool>,
    ) -> Result<DiscoveryHandle, DiscoveryError> {
        let socket = Arc::new(bind_discovery_socket(
            config.udp_bind_addr,
            config.enable_multicast,
        )?);
        let local_port = socket.local_addr()?.port();
        let trigger = Arc::new(Notify::new());

        let (raw_tx, mut raw_rx) = mpsc::channel::<DiscoveredPeer>(128);

        // Optional mDNS advertisement + browsing.
        let mdns_handle = if config.enable_mdns {
            match MdnsHandle::start(local_identity.clone(), raw_tx.clone()) {
                Ok(h) => Some(h),
                Err(e) => {
                    warn!("mDNS unavailable, continuing with UDP discovery only: {e}");
                    None
                }
            }
        } else {
            None
        };

        // UDP listener task.
        {
            let sock = Arc::clone(&socket);
            let local_id = local_identity.clone();
            let self_id = local_identity.device_id.clone();
            let tx = raw_tx.clone();
            let mut sd = shutdown_rx.clone();
            let reply_cooldown = config.dedupe_window.max(Duration::from_secs(2));
            tokio::spawn(async move {
                let mut buf = vec![0u8; MAX_PACKET_BYTES];
                let mut recent_replies: HashMap<SocketAddr, Instant> = HashMap::new();
                loop {
                    tokio::select! {
                        changed = sd.changed() => {
                            if changed.is_err() || *sd.borrow() {
                                break;
                            }
                        }
                        recv = sock.recv_from(&mut buf) => {
                            match recv {
                                Ok((len, src)) => {
                                    if let Some(peer) = parse_udp_discovery(&buf[..len], src, &self_id) {
                                        if tx.send(peer).await.is_err() {
                                            break;
                                        }
                                        // Reply unicast to the sender's UDP address (throttled) so peers
                                        // behind NAT (e.g., Android Emulator via 10.0.2.2) receive our identity.
                                        let now = Instant::now();
                                        recent_replies.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
                                        let should_reply = recent_replies
                                            .get(&src)
                                            .map(|last| now.duration_since(*last) >= reply_cooldown)
                                            .unwrap_or(true);
                                        if should_reply {
                                            recent_replies.insert(src, now);
                                            if let Some(bytes) = encode_announcement(&local_id) {
                                                if let Err(e) = sock.send_to(&bytes, src).await {
                                                    debug!(%src, "UDP discovery unicast reply skipped: {e}");
                                                }
                                            }
                                        }
                                    }
                                }
                                Err(e) => {
                                    warn!("UDP discovery recv error: {e}");
                                    time::sleep(Duration::from_millis(100)).await;
                                }
                            }
                        }
                    }
                }
            });
        }

        // UDP announcer task (periodic + on-demand probes).
        {
            let sock = Arc::clone(&socket);
            let id = local_identity.clone();
            let trig = Arc::clone(&trigger);
            let extra = config.extra_targets.clone();
            let interval_dur = config.announce_interval;
            let bind_port = config.udp_bind_addr.port();
            let mut sd = shutdown_rx.clone();

            tokio::spawn(async move {
                let mut ticker = time::interval(interval_dur);
                // Send immediate initial announcement.
                send_announcement(&sock, &id, bind_port, &extra).await;
                loop {
                    tokio::select! {
                        changed = sd.changed() => {
                            if changed.is_err() || *sd.borrow() {
                                break;
                            }
                        }
                        _ = ticker.tick() => {
                            send_announcement(&sock, &id, bind_port, &extra).await;
                        }
                        _ = trig.notified() => {
                            send_announcement(&sock, &id, bind_port, &extra).await;
                        }
                    }
                }
            });
        }

        // Deduplication and lifecycle task.
        {
            let dedupe_window = config.dedupe_window;
            tokio::spawn(async move {
                let mut recent: HashMap<(String, SocketAddr), Instant> = HashMap::new();
                loop {
                    tokio::select! {
                        changed = shutdown_rx.changed() => {
                            if changed.is_err() || *shutdown_rx.borrow() {
                                break;
                            }
                        }
                        maybe_peer = raw_rx.recv() => {
                            let Some(peer) = maybe_peer else { break };
                            let key = (peer.identity.device_id.clone(), peer.addr);
                            let now = Instant::now();
                            recent.retain(|_, ts| now.duration_since(*ts) < Duration::from_secs(60));
                            if let Some(last) = recent.get(&key) {
                                if now.duration_since(*last) < dedupe_window {
                                    continue;
                                }
                            }
                            recent.insert(key, now);
                            if peer_tx.send(peer).await.is_err() {
                                break;
                            }
                        }
                    }
                }
                if let Some(h) = mdns_handle {
                    h.shutdown();
                }
                info!("Discovery service stopped");
            });
        }

        Ok(DiscoveryHandle {
            trigger,
            local_port,
        })
    }
}

fn encode_announcement(identity: &IdentityPayload) -> Option<Vec<u8>> {
    let pkt = Packet::new(PacketType::DeviceDiscovered, identity).ok()?;
    pkt.to_bytes().ok()
}

async fn send_announcement(
    sock: &UdpSocket,
    identity: &IdentityPayload,
    udp_port: u16,
    extra_targets: &[SocketAddr],
) {
    let Some(bytes) = encode_announcement(identity) else {
        return;
    };

    let targets = discovery_targets(udp_port, extra_targets);
    for target in targets {
        if let Err(e) = sock.send_to(&bytes, target).await {
            debug!(%target, "UDP discovery send skipped: {e}");
        }
    }
}

fn parse_udp_discovery(raw: &[u8], src: SocketAddr, self_id: &str) -> Option<DiscoveredPeer> {
    let pkt = match Packet::from_bytes_validated(raw) {
        Ok(p) => p,
        Err(e) => {
            debug!(%src, "ignoring invalid UDP discovery packet: {e}");
            return None;
        }
    };
    if pkt.packet_type != PacketType::DeviceDiscovered {
        return None;
    }
    let identity: IdentityPayload = match pkt.parse_payload() {
        Ok(id) => id,
        Err(e) => {
            debug!(%src, "invalid discovery identity payload: {e}");
            return None;
        }
    };
    if identity.validate().is_err() {
        return None;
    }
    if identity.device_id == self_id {
        return None;
    }

    let tcp_addr = SocketAddr::new(src.ip(), identity.tcp_port);
    Some(DiscoveredPeer {
        identity,
        addr: tcp_addr,
        source: DiscoverySource::Udp,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use connect_protocol::{DeviceType, PROTOCOL_VERSION};
    use tokio::sync::watch;

    #[tokio::test]
    async fn two_instances_discover_each_other_via_udp() {
        let (sd_tx, sd_rx) = watch::channel(false);

        // Bind two distinct localhost UDP ports to test discovery without LAN multicast dependence.
        let sock_probe_a = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port_a = sock_probe_a.local_addr().unwrap().port();
        drop(sock_probe_a);

        let sock_probe_b = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port_b = sock_probe_b.local_addr().unwrap().port();
        drop(sock_probe_b);

        let id_a = IdentityPayload {
            device_id: "dev-a".into(),
            device_name: "Laptop A".into(),
            device_type: DeviceType::Laptop,
            protocol_version: PROTOCOL_VERSION,
            tcp_port: 18160,
            cert_fingerprint: "a".repeat(64),
            capabilities: vec!["clipboard".into()],
        };
        let id_b = IdentityPayload {
            device_id: "dev-b".into(),
            device_name: "Desktop B".into(),
            device_type: DeviceType::Desktop,
            protocol_version: PROTOCOL_VERSION,
            tcp_port: 18161,
            cert_fingerprint: "b".repeat(64),
            capabilities: vec!["clipboard".into()],
        };

        let (tx_a, mut rx_a) = mpsc::channel(16);
        let (tx_b, mut rx_b) = mpsc::channel(16);

        let cfg_a = DiscoveryConfig {
            udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port_a),
            enable_mdns: false,
            enable_multicast: false,
            announce_interval: Duration::from_millis(200),
            dedupe_window: Duration::from_millis(500),
            extra_targets: vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port_b)],
        };
        let cfg_b = DiscoveryConfig {
            udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port_b),
            enable_mdns: false,
            enable_multicast: false,
            announce_interval: Duration::from_millis(200),
            dedupe_window: Duration::from_millis(500),
            extra_targets: vec![SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port_a)],
        };

        let _h_a = DiscoveryService::start(cfg_a, id_a, tx_a, sd_rx.clone())
            .await
            .unwrap();
        let _h_b = DiscoveryService::start(cfg_b, id_b, tx_b, sd_rx)
            .await
            .unwrap();

        let seen_by_a = time::timeout(Duration::from_secs(3), rx_a.recv())
            .await
            .expect("timeout waiting for A")
            .expect("channel open");
        let seen_by_b = time::timeout(Duration::from_secs(3), rx_b.recv())
            .await
            .expect("timeout waiting for B")
            .expect("channel open");

        assert_eq!(seen_by_a.identity.device_id, "dev-b");
        assert_eq!(seen_by_b.identity.device_id, "dev-a");

        let _ = sd_tx.send(true);
    }

    #[tokio::test]
    async fn unicast_probe_receives_reply_on_sender_port() {
        let (sd_tx, sd_rx) = watch::channel(false);
        let sock_probe = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = sock_probe.local_addr().unwrap().port();
        drop(sock_probe);

        let daemon_id = IdentityPayload {
            device_id: "dev-daemon".into(),
            device_name: "404OS Laptop".into(),
            device_type: DeviceType::Laptop,
            protocol_version: PROTOCOL_VERSION,
            tcp_port: 17161,
            cert_fingerprint: "c".repeat(64),
            capabilities: vec!["clipboard".into()],
        };
        let client_id = IdentityPayload {
            device_id: "dev-emu".into(),
            device_name: "Android Emulator".into(),
            device_type: DeviceType::Phone,
            protocol_version: PROTOCOL_VERSION,
            tcp_port: 17161,
            cert_fingerprint: "d".repeat(64),
            capabilities: vec!["clipboard".into()],
        };

        let (tx, mut rx) = mpsc::channel(16);
        let cfg = DiscoveryConfig {
            udp_bind_addr: SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port),
            enable_mdns: false,
            enable_multicast: false,
            announce_interval: Duration::from_secs(60),
            dedupe_window: Duration::from_millis(500),
            extra_targets: vec![],
        };
        let _handle = DiscoveryService::start(cfg, daemon_id.clone(), tx, sd_rx)
            .await
            .unwrap();

        let probe_sock = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let daemon_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let probe_bytes = encode_announcement(&client_id).unwrap();
        probe_sock.send_to(&probe_bytes, daemon_addr).await.unwrap();

        let seen_by_daemon = time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .expect("daemon did not receive probe")
            .expect("channel open");
        assert_eq!(seen_by_daemon.identity.device_id, "dev-emu");

        let mut reply_buf = vec![0u8; MAX_PACKET_BYTES];
        let (n, src) = time::timeout(Duration::from_secs(3), probe_sock.recv_from(&mut reply_buf))
            .await
            .expect("probe socket did not receive unicast reply")
            .unwrap();
        let reply_peer = parse_udp_discovery(&reply_buf[..n], src, &client_id.device_id)
            .expect("reply must parse as valid daemon identity");
        assert_eq!(reply_peer.identity.device_id, daemon_id.device_id);

        let _ = sd_tx.send(true);
    }
}
