use std::collections::HashMap;
use std::net::SocketAddr;

use connect_protocol::{DeviceType, IdentityPayload, PROTOCOL_VERSION};
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use crate::error::DiscoveryError;
use crate::udp::active_ipv4_addrs;
use crate::DiscoveredPeer;

/// DNS-SD service type for 404 Connect.
pub const MDNS_SERVICE_TYPE: &str = "_404connect._tcp.local.";

/// Manages mDNS/DNS-SD advertisement and browsing via `mdns-sd`.
pub struct MdnsHandle {
    daemon: ServiceDaemon,
    fullname: String,
}

impl MdnsHandle {
    pub fn start(
        local_identity: IdentityPayload,
        event_tx: mpsc::Sender<DiscoveredPeer>,
    ) -> Result<Self, DiscoveryError> {
        let daemon = ServiceDaemon::new()
            .map_err(|e| DiscoveryError::Mdns(format!("failed to start mDNS daemon: {e}")))?;

        let short_id: String = local_identity.device_id.chars().take(12).collect();
        let instance_name = format!("404connect-{short_id}");
        let host_label = sanitize_host_label(&local_identity.device_name);
        let host_fqdn = format!("{host_label}-{short_id}.local.");

        let mut props = HashMap::new();
        props.insert("id".to_owned(), local_identity.device_id.clone());
        props.insert("name".to_owned(), local_identity.device_name.clone());
        props.insert("type".to_owned(), local_identity.device_type.to_string());
        props.insert("fp".to_owned(), local_identity.cert_fingerprint.clone());
        props.insert("ver".to_owned(), PROTOCOL_VERSION.to_string());
        props.insert("caps".to_owned(), local_identity.capabilities.join(","));

        let ips: Vec<std::net::IpAddr> = active_ipv4_addrs()
            .into_iter()
            .map(std::net::IpAddr::V4)
            .collect();

        let service_info = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &instance_name,
            &host_fqdn,
            ips.as_slice(),
            local_identity.tcp_port,
            Some(props),
        )
        .map_err(|e| DiscoveryError::Mdns(format!("invalid mDNS ServiceInfo: {e}")))?;

        let fullname = service_info.get_fullname().to_owned();
        daemon
            .register(service_info)
            .map_err(|e| DiscoveryError::Mdns(format!("mDNS register failed: {e}")))?;

        let receiver = daemon
            .browse(MDNS_SERVICE_TYPE)
            .map_err(|e| DiscoveryError::Mdns(format!("mDNS browse failed: {e}")))?;

        let self_id = local_identity.device_id;
        tokio::task::spawn_blocking(move || {
            while let Ok(event) = receiver.recv() {
                match event {
                    ServiceEvent::ServiceResolved(info) => {
                        if let Some(peer) = parse_mdns_info(&info, &self_id) {
                            if event_tx.blocking_send(peer).is_err() {
                                break;
                            }
                        }
                    }
                    ServiceEvent::SearchStopped(_) => break,
                    other => {
                        debug!(?other, "mDNS event");
                    }
                }
            }
        });

        Ok(Self { daemon, fullname })
    }

    pub fn shutdown(self) {
        if let Err(e) = self.daemon.unregister(&self.fullname) {
            warn!("mDNS unregister error: {e}");
        }
        let _ = self.daemon.shutdown();
    }
}

fn parse_mdns_info(info: &ServiceInfo, self_device_id: &str) -> Option<DiscoveredPeer> {
    let props = info.get_properties();
    let device_id = props.get_property_val_str("id")?.to_owned();
    if device_id == self_device_id {
        return None;
    }
    let device_name = props
        .get_property_val_str("name")
        .unwrap_or("404OS Device")
        .to_owned();
    let device_type = match props.get_property_val_str("type").unwrap_or("unknown") {
        "desktop" => DeviceType::Desktop,
        "laptop" => DeviceType::Laptop,
        "phone" => DeviceType::Phone,
        "tablet" => DeviceType::Tablet,
        _ => DeviceType::Unknown,
    };
    let cert_fingerprint = props.get_property_val_str("fp")?.to_owned();
    if cert_fingerprint.len() != 64 {
        return None;
    }
    let capabilities = props
        .get_property_val_str("caps")
        .unwrap_or("")
        .split(',')
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect();

    let port = info.get_port();
    let ip = info
        .get_addresses_v4()
        .into_iter()
        .next()
        .map(|v4| std::net::IpAddr::V4(*v4))
        .or_else(|| info.get_addresses().iter().next().copied())?;

    Some(DiscoveredPeer {
        identity: IdentityPayload {
            device_id,
            device_name,
            device_type,
            protocol_version: PROTOCOL_VERSION,
            tcp_port: port,
            cert_fingerprint,
            capabilities,
        },
        addr: SocketAddr::new(ip, port),
        source: crate::DiscoverySource::Mdns,
    })
}

fn sanitize_host_label(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .take(32)
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "404os".to_owned()
    } else {
        trimmed.to_owned()
    }
}
