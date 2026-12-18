use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use connect_protocol::{Packet, PacketType};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tracing::debug;

use crate::error::CoreError;

/// Capability plugin trait decoupled from transport and desktop UI layers.
#[async_trait]
pub trait ConnectPlugin: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn handled_packet_types(&self) -> &'static [PacketType];

    async fn on_packet(&self, device_id: &str, packet: &Packet) -> Result<(), CoreError>;
}

/// Public snapshot of a registered plugin's state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginStatus {
    pub name: String,
    pub description: String,
    pub enabled: bool,
}

struct RegisteredPlugin {
    plugin: Arc<dyn ConnectPlugin>,
    enabled: bool,
}

/// Manages independently toggleable capability plugins.
pub struct PluginManager {
    plugins: RwLock<HashMap<String, RegisteredPlugin>>,
}

impl PluginManager {
    pub fn new(initial_enabled: &[String]) -> Self {
        let mut map = HashMap::new();
        let builtins: Vec<Arc<dyn ConnectPlugin>> = vec![
            Arc::new(CapabilityStubPlugin {
                name: "clipboard",
                description: "Synchronize clipboard contents between paired devices",
                packets: &[
                    PacketType::ClipboardUpdate,
                    PacketType::ClipboardAck,
                    PacketType::ClipboardSyncRequest,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "notifications",
                description: "Synchronize desktop and mobile notifications",
                packets: &[
                    PacketType::NotificationCreated,
                    PacketType::NotificationDismiss,
                    PacketType::NotificationAck,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "file_transfer",
                description: "Metadata coordination for dedicated binary file streams",
                packets: &[
                    PacketType::FileTransferRequest,
                    PacketType::FileTransferAccept,
                    PacketType::FileTransferReject,
                    PacketType::FileTransferChunk,
                    PacketType::FileTransferProgress,
                    PacketType::FileTransferComplete,
                    PacketType::FileTransferCancel,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "battery",
                description: "Monitor paired device battery and status telemetry",
                packets: &[
                    PacketType::DeviceStatus,
                    PacketType::DeviceStatusUpdate,
                    PacketType::DeviceStatusRequest,
                    PacketType::DeviceStatusResponse,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "media",
                description: "Control supported Android media playback sessions via MPRIS",
                packets: &[
                    PacketType::MediaMetadata,
                    PacketType::MediaControl,
                    PacketType::MediaRequest,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "browser",
                description: "Share URLs with explicit confirmation before opening",
                packets: &[PacketType::BrowserUrlShare],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "telephony",
                description: "Present incoming Android call and SMS alerts on the desktop",
                packets: &[PacketType::TelephonyCallEvent, PacketType::TelephonySmsEvent],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "camera",
                description: "Receive authenticated Android CameraX frames via binary 404S channel",
                packets: &[
                    PacketType::StreamStart,
                    PacketType::StreamStop,
                    PacketType::StreamStatus,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "screen_mirror",
                description: "Receive authorized Android MediaProjection frames via binary 404S channel",
                packets: &[
                    PacketType::StreamStart,
                    PacketType::StreamStop,
                    PacketType::StreamStatus,
                ],
            }),
            Arc::new(CapabilityStubPlugin {
                name: "remote_input",
                description: "Explicitly consented time-bounded remote input requests",
                packets: &[
                    PacketType::RemoteInputRequest,
                    PacketType::RemoteInputConsent,
                    PacketType::RemoteInputEvent,
                    PacketType::RemoteInputStop,
                ],
            }),
        ];

        for plugin in builtins {
            let name = plugin.name().to_owned();
            let enabled = initial_enabled.iter().any(|p| p == &name);
            map.insert(name, RegisteredPlugin { plugin, enabled });
        }

        Self {
            plugins: RwLock::new(map),
        }
    }

    pub async fn register(&self, plugin: Arc<dyn ConnectPlugin>, enabled: bool) {
        let name = plugin.name().to_owned();
        self.plugins
            .write()
            .await
            .insert(name, RegisteredPlugin { plugin, enabled });
    }

    pub async fn enable(&self, name: &str) -> Result<(), CoreError> {
        let mut guard = self.plugins.write().await;
        let entry = guard
            .get_mut(name)
            .ok_or_else(|| CoreError::PluginNotFound(name.to_owned()))?;
        entry.enabled = true;
        Ok(())
    }

    pub async fn disable(&self, name: &str) -> Result<(), CoreError> {
        let mut guard = self.plugins.write().await;
        let entry = guard
            .get_mut(name)
            .ok_or_else(|| CoreError::PluginNotFound(name.to_owned()))?;
        entry.enabled = false;
        Ok(())
    }

    pub async fn is_enabled(&self, name: &str) -> bool {
        self.plugins
            .read()
            .await
            .get(name)
            .map(|e| e.enabled)
            .unwrap_or(false)
    }

    pub async fn enabled_capabilities(&self) -> Vec<String> {
        let mut caps: Vec<String> = self
            .plugins
            .read()
            .await
            .iter()
            .filter(|(_, p)| p.enabled)
            .map(|(k, _)| k.clone())
            .collect();
        caps.sort();
        caps
    }

    pub async fn list(&self) -> Vec<PluginStatus> {
        let mut out: Vec<PluginStatus> = self
            .plugins
            .read()
            .await
            .values()
            .map(|p| PluginStatus {
                name: p.plugin.name().to_owned(),
                description: p.plugin.description().to_owned(),
                enabled: p.enabled,
            })
            .collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    pub async fn dispatch(&self, device_id: &str, packet: &Packet) -> Result<bool, CoreError> {
        let target_plugin: Option<Arc<dyn ConnectPlugin>> = {
            let guard = self.plugins.read().await;
            guard
                .values()
                .find(|entry| {
                    entry.enabled
                        && entry
                            .plugin
                            .handled_packet_types()
                            .contains(&packet.packet_type)
                })
                .map(|entry| Arc::clone(&entry.plugin))
        };

        if let Some(plugin) = target_plugin {
            plugin.on_packet(device_id, packet).await?;
            return Ok(true);
        }
        Ok(false)
    }
}

struct CapabilityStubPlugin {
    name: &'static str,
    description: &'static str,
    packets: &'static [PacketType],
}

#[async_trait]
impl ConnectPlugin for CapabilityStubPlugin {
    fn name(&self) -> &'static str {
        self.name
    }

    fn description(&self) -> &'static str {
        self.description
    }

    fn handled_packet_types(&self) -> &'static [PacketType] {
        self.packets
    }

    async fn on_packet(&self, device_id: &str, packet: &Packet) -> Result<(), CoreError> {
        debug!(
            plugin = self.name,
            %device_id,
            packet_type = packet.packet_type.as_str(),
            "received plugin packet on authenticated channel"
        );
        Ok(())
    }
}
