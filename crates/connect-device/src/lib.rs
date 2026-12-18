use std::collections::HashMap;
use std::net::SocketAddr;

use chrono::{DateTime, Duration, Utc};
use connect_protocol::DeviceType;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

/// Lifecycle state of a remote device known to the daemon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Discovered,
    Connecting,
    PairingPending,
    Connected,
    Revoked,
}

impl std::fmt::Display for ConnectionState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::Disconnected => "disconnected",
            Self::Discovered => "discovered",
            Self::Connecting => "connecting",
            Self::PairingPending => "pairing_pending",
            Self::Connected => "connected",
            Self::Revoked => "revoked",
        };
        f.write_str(s)
    }
}

/// Complete state tracked per remote device in the central registry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub device_id: String,
    pub device_name: String,
    pub device_type: DeviceType,
    pub connection_state: ConnectionState,
    pub last_seen: DateTime<Utc>,
    pub paired: bool,
    pub revoked: bool,
    pub capabilities: Vec<String>,
    pub cert_fingerprint: Option<String>,
    pub addresses: Vec<SocketAddr>,
}

/// Thread-safe central device registry supporting multiple simultaneous devices.
#[derive(Debug, Default)]
pub struct DeviceRegistry {
    devices: RwLock<HashMap<String, DeviceRecord>>,
}

impl DeviceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seed the registry on startup from persisted paired devices in SQLite.
    pub async fn seed_paired(&self, records: Vec<DeviceRecord>) {
        let mut guard = self.devices.write().await;
        for rec in records {
            guard.insert(rec.device_id.clone(), rec);
        }
    }

    /// Record or refresh a discovered device on the network.
    ///
    /// Never promotes an unpaired or revoked device to paired/connected trust.
    /// Returns `true` if this was a newly discovered device or changed availability.
    pub async fn upsert_discovered(
        &self,
        device_id: String,
        device_name: String,
        device_type: DeviceType,
        cert_fingerprint: String,
        capabilities: Vec<String>,
        addr: SocketAddr,
    ) -> (DeviceRecord, bool) {
        let now = Utc::now();
        let mut guard = self.devices.write().await;
        if let Some(existing) = guard.get_mut(&device_id) {
            existing.device_name = device_name;
            existing.device_type = device_type;
            existing.last_seen = now;
            if !capabilities.is_empty() {
                existing.capabilities = capabilities;
            }
            if !existing.addresses.contains(&addr) {
                existing.addresses.insert(0, addr);
                existing.addresses.truncate(8);
            }
            // Only preserve existing fingerprint if already paired, otherwise update observed fp.
            if !existing.paired {
                existing.cert_fingerprint = Some(cert_fingerprint);
            }
            let was_offline = matches!(existing.connection_state, ConnectionState::Disconnected);
            if was_offline && !existing.revoked {
                existing.connection_state = ConnectionState::Discovered;
            }
            return (existing.clone(), was_offline);
        }

        let record = DeviceRecord {
            device_id: device_id.clone(),
            device_name,
            device_type,
            connection_state: ConnectionState::Discovered,
            last_seen: now,
            paired: false,
            revoked: false,
            capabilities,
            cert_fingerprint: Some(cert_fingerprint),
            addresses: vec![addr],
        };
        guard.insert(device_id, record.clone());
        (record, true)
    }

    pub async fn set_connected(
        &self,
        device_id: &str,
        device_name: String,
        device_type: DeviceType,
        cert_fingerprint: String,
        capabilities: Vec<String>,
        paired: bool,
        addr: Option<SocketAddr>,
    ) -> DeviceRecord {
        let now = Utc::now();
        let mut guard = self.devices.write().await;
        let entry = guard
            .entry(device_id.to_owned())
            .or_insert_with(|| DeviceRecord {
                device_id: device_id.to_owned(),
                device_name: device_name.clone(),
                device_type,
                connection_state: ConnectionState::Connected,
                last_seen: now,
                paired,
                revoked: false,
                capabilities: capabilities.clone(),
                cert_fingerprint: Some(cert_fingerprint.clone()),
                addresses: Vec::new(),
            });

        entry.device_name = device_name;
        entry.device_type = device_type;
        entry.connection_state = ConnectionState::Connected;
        entry.last_seen = now;
        entry.paired = paired;
        entry.revoked = false;
        entry.cert_fingerprint = Some(cert_fingerprint);
        if !capabilities.is_empty() {
            entry.capabilities = capabilities;
        }
        if let Some(a) = addr {
            if !entry.addresses.contains(&a) {
                entry.addresses.insert(0, a);
                entry.addresses.truncate(8);
            }
        }
        entry.clone()
    }

    pub async fn set_pairing_pending(&self, device_id: &str) {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.connection_state = ConnectionState::PairingPending;
            entry.last_seen = Utc::now();
        }
    }

    pub async fn set_paired(&self, device_id: &str, cert_fingerprint: String) {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.paired = true;
            entry.revoked = false;
            entry.cert_fingerprint = Some(cert_fingerprint);
            entry.last_seen = Utc::now();
        }
    }

    pub async fn set_disconnected(&self, device_id: &str) -> Option<DeviceRecord> {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            if !entry.revoked {
                entry.connection_state = ConnectionState::Disconnected;
            }
            return Some(entry.clone());
        }
        None
    }

    pub async fn rename_device(&self, device_id: &str, new_name: &str) {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.device_name = new_name.trim().to_owned();
        }
    }

    pub async fn set_revoked(&self, device_id: &str) -> Option<DeviceRecord> {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.paired = false;
            entry.revoked = true;
            entry.connection_state = ConnectionState::Revoked;
            return Some(entry.clone());
        }
        None
    }

    pub async fn touch(&self, device_id: &str) {
        let mut guard = self.devices.write().await;
        if let Some(entry) = guard.get_mut(device_id) {
            entry.last_seen = Utc::now();
        }
    }

    pub async fn get(&self, device_id: &str) -> Option<DeviceRecord> {
        self.devices.read().await.get(device_id).cloned()
    }

    pub async fn list(&self) -> Vec<DeviceRecord> {
        let mut items: Vec<DeviceRecord> = self.devices.read().await.values().cloned().collect();
        items.sort_by(|a, b| a.device_id.cmp(&b.device_id));
        items
    }

    /// Transition discovered (non-connected) devices to `Disconnected` if not seen within `ttl`.
    pub async fn expire_stale(&self, ttl: Duration) -> Vec<DeviceRecord> {
        let cutoff = Utc::now() - ttl;
        let mut expired = Vec::new();
        let mut guard = self.devices.write().await;
        for entry in guard.values_mut() {
            if entry.connection_state == ConnectionState::Discovered && entry.last_seen < cutoff {
                entry.connection_state = ConnectionState::Disconnected;
                expired.push(entry.clone());
            }
        }
        expired
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[tokio::test]
    async fn registry_tracks_multiple_devices_and_revocation() {
        let registry = DeviceRegistry::new();
        let addr1 = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 17160);
        let addr2 = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 17161);

        let (rec1, newly) = registry
            .upsert_discovered(
                "dev-1".into(),
                "Pixel".into(),
                DeviceType::Phone,
                "a".repeat(64),
                vec!["clipboard".into()],
                addr1,
            )
            .await;
        assert!(newly);
        assert!(!rec1.paired);
        assert_eq!(rec1.connection_state, ConnectionState::Discovered);

        // Duplicate discovery does not re-flag as new and keeps paired=false.
        let (_, newly_again) = registry
            .upsert_discovered(
                "dev-1".into(),
                "Pixel".into(),
                DeviceType::Phone,
                "a".repeat(64),
                vec!["clipboard".into()],
                addr1,
            )
            .await;
        assert!(!newly_again);

        registry
            .set_connected(
                "dev-2",
                "Desktop".into(),
                DeviceType::Desktop,
                "b".repeat(64),
                vec![],
                true,
                Some(addr2),
            )
            .await;

        assert_eq!(registry.list().await.len(), 2);

        let revoked = registry.set_revoked("dev-2").await.unwrap();
        assert!(revoked.revoked);
        assert!(!revoked.paired);
        assert_eq!(revoked.connection_state, ConnectionState::Revoked);
    }
}
