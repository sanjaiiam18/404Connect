use std::path::PathBuf;
use std::sync::Arc;

use connect_core::{ConnectEngine, CoreError, CoreEvent, SyncPreferencesRecord, GLOBAL_PREFS_DEVICE_ID};
use connect_protocol::RemoteInputEventPayload;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;
use tracing::{debug, info, warn};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Type;
use zbus::{fdo, interface, Connection};

/// Default D-Bus service name for 404 Connect.
///
/// Note: The D-Bus specification forbids dot-separated bus/interface segments from
/// beginning with a digit (`4`), so `org._404OS.Connect` is used as the compliant
/// bus/interface identifier while preserving `/org/404OS/Connect` as the object path.
pub const DEFAULT_DBUS_SERVICE: &str = "org._404OS.Connect";
pub const DBUS_OBJECT_PATH: &str = "/org/404OS/Connect";
pub const DBUS_MANAGER_INTERFACE: &str = "org._404OS.Connect.Manager";

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusDeviceInfo {
    pub device_id: String,
    pub device_name: String,
    pub device_type: String,
    pub connection_state: String,
    pub last_seen_unix: i64,
    pub paired: bool,
    pub revoked: bool,
    pub capabilities: Vec<String>,
    pub cert_fingerprint: String,
    pub addresses: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusConnectionStatus {
    pub device_id: String,
    pub device_name: String,
    pub cert_fingerprint: String,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub total_known_devices: u32,
    pub paired_devices: u32,
    pub connected_devices: u32,
    pub enabled_plugins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusPluginStatus {
    pub name: String,
    pub description: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusTransferInfo {
    pub transfer_id: String,
    pub device_id: String,
    pub direction: String,
    pub file_name: String,
    pub local_path: String,
    pub file_size: u64,
    pub bytes_transferred: u64,
    pub expected_sha256: String,
    pub verified: bool,
    pub state: String,
    pub error: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusNotificationInfo {
    pub notification_id: String,
    pub device_id: String,
    pub app_name: String,
    pub package_name: String,
    pub title: String,
    pub body_preview: String,
    pub dismissed: bool,
    pub privacy_redacted: bool,
    pub posted_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusDeviceStatus {
    pub device_id: String,
    pub online: bool,
    pub battery_percent: i32,
    pub charging: bool,
    pub device_model: String,
    pub connection_state: String,
    pub last_sync_unix: i64,
    pub wifi_connected: bool,
    pub signal_strength_dbm: i32,
    pub active_plugins: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusSyncEvent {
    pub event_id: String,
    pub source_device_id: String,
    pub destination_device_id: String,
    pub event_type: String,
    pub timestamp_unix: i64,
    pub direction: String,
    pub status: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusSyncPreferences {
    pub device_id: String,
    pub clipboard_enabled: bool,
    pub clipboard_max_bytes: u32,
    pub file_transfer_enabled: bool,
    pub download_dir: String,
    pub auto_accept_files: bool,
    pub notifications_enabled: bool,
    pub notification_show_body: bool,
    pub notification_sync_dismiss: bool,
    pub blocked_packages: Vec<String>,
    pub device_status_enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusMediaState {
    pub device_id: String,
    pub supported: bool,
    pub player_name: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playback_state: String,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub can_play: bool,
    pub can_pause: bool,
    pub can_next: bool,
    pub can_previous: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusMediaVolumeState {
    pub can_adjust_volume: bool,
    pub volume_percent: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusSharedUrl {
    pub event_id: String,
    pub device_id: String,
    pub direction: String,
    pub url: String,
    pub title: String,
    pub opened: bool,
    pub timestamp_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusTelephonyEvent {
    pub event_id: String,
    pub device_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub privacy_redacted: bool,
    pub timestamp_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusStreamingSession {
    pub stream_id: String,
    pub device_id: String,
    pub kind: String,
    pub active: bool,
    pub width: u16,
    pub height: u16,
    pub target_fps: u8,
    pub measured_fps: f64,
    pub latency_ms: u64,
    pub seq: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusStreamFrame {
    pub seq: u64,
    pub width: u16,
    pub height: u16,
    pub latency_ms: u64,
    pub measured_fps: f64,
    pub jpeg_bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusCameraProbe {
    pub pipewire_available: bool,
    pub v4l2_devices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusRemoteInputState {
    pub session_id: String,
    pub device_id: String,
    pub active: bool,
    pub expires_at_unix: i64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct DbusClipboardHistoryItem {
    pub direction: String,
    pub text: String,
    pub timestamp_unix: i64,
}

/// D-Bus handler struct decoupled from transport and UI details.
pub struct ConnectManagerIpc {
    engine: Arc<ConnectEngine>,
}

impl ConnectManagerIpc {
    pub fn new(engine: Arc<ConnectEngine>) -> Self {
        Self { engine }
    }
}

#[interface(name = "org._404OS.Connect.Manager")]
impl ConnectManagerIpc {
    async fn get_devices(&self) -> fdo::Result<Vec<DbusDeviceInfo>> {
        let list = self.engine.get_devices().await;
        Ok(list
            .into_iter()
            .map(|d| DbusDeviceInfo {
                device_id: d.device_id,
                device_name: d.device_name,
                device_type: d.device_type.to_string(),
                connection_state: d.connection_state.to_string(),
                last_seen_unix: d.last_seen.timestamp(),
                paired: d.paired,
                revoked: d.revoked,
                capabilities: d.capabilities,
                cert_fingerprint: d.cert_fingerprint.unwrap_or_default(),
                addresses: d.addresses.into_iter().map(|a| a.to_string()).collect(),
            })
            .collect())
    }

    async fn discover_devices(&self) -> fdo::Result<()> {
        self.engine.trigger_discovery();
        Ok(())
    }

    async fn pair_device(
        &self,
        device_id: &str,
        verification_code: &str,
    ) -> fdo::Result<String> {
        self.engine
            .pair_device(device_id, verification_code)
            .await
            .map_err(map_core_err)
    }

    async fn create_pairing_qr(&self) -> fdo::Result<String> {
        self.engine.create_pairing_qr().map_err(map_core_err)
    }

    async fn pair_with_qr(&self, qr_uri: &str) -> fdo::Result<String> {
        self.engine
            .pair_with_qr(qr_uri)
            .await
            .map_err(map_core_err)
    }

    async fn reject_pairing(&self, device_id: &str, reason: &str) -> fdo::Result<()> {
        self.engine
            .reject_pairing(device_id, reason)
            .await
            .map_err(map_core_err)
    }

    async fn unpair_device(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .unpair_device(device_id)
            .await
            .map_err(map_core_err)
    }

    async fn connect_device(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .connect_device_by_id(device_id)
            .await
            .map_err(map_core_err)
    }

    async fn disconnect_device(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .disconnect_device(device_id, "disconnected by desktop user")
            .await
            .map_err(map_core_err)
    }

    async fn get_connection_status(&self) -> fdo::Result<DbusConnectionStatus> {
        let s = self.engine.get_connection_status().await;
        Ok(DbusConnectionStatus {
            device_id: s.device_id,
            device_name: s.device_name,
            cert_fingerprint: s.cert_fingerprint,
            tcp_port: s.tcp_port,
            udp_port: s.udp_port,
            total_known_devices: s.total_known_devices as u32,
            paired_devices: s.paired_devices as u32,
            connected_devices: s.connected_devices as u32,
            enabled_plugins: s.enabled_plugins,
        })
    }

    async fn enable_plugin(&self, plugin_name: &str) -> fdo::Result<()> {
        self.engine
            .enable_plugin(plugin_name)
            .await
            .map_err(map_core_err)
    }

    async fn disable_plugin(&self, plugin_name: &str) -> fdo::Result<()> {
        self.engine
            .disable_plugin(plugin_name)
            .await
            .map_err(map_core_err)
    }

    async fn list_plugins(&self) -> fdo::Result<Vec<DbusPluginStatus>> {
        Ok(self
            .engine
            .list_plugins()
            .await
            .into_iter()
            .map(|p| DbusPluginStatus {
                name: p.name,
                description: p.description,
                enabled: p.enabled,
            })
            .collect())
    }

    async fn push_clipboard(&self, device_id: &str, text: &str) -> fdo::Result<String> {
        let target = if device_id.trim().is_empty() {
            None
        } else {
            Some(device_id)
        };
        self.engine
            .send_clipboard(target, text)
            .await
            .map_err(map_core_err)
    }

    async fn request_clipboard_sync(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .request_clipboard_sync(device_id)
            .await
            .map_err(map_core_err)
    }

    async fn send_files(&self, device_id: &str, file_paths: Vec<String>) -> fdo::Result<Vec<String>> {
        let paths: Vec<PathBuf> = file_paths.into_iter().map(PathBuf::from).collect();
        self.engine
            .send_files(device_id, &paths)
            .await
            .map_err(map_core_err)
    }

    async fn pause_transfer(&self, transfer_id: &str) -> fdo::Result<()> {
        self.engine
            .pause_transfer(transfer_id)
            .await
            .map_err(map_core_err)
    }

    async fn resume_transfer(&self, transfer_id: &str) -> fdo::Result<()> {
        self.engine
            .resume_transfer(transfer_id)
            .await
            .map_err(map_core_err)
    }

    async fn cancel_transfer(&self, transfer_id: &str, reason: &str) -> fdo::Result<()> {
        self.engine
            .cancel_transfer(transfer_id, reason)
            .await
            .map_err(map_core_err)
    }

    async fn list_transfers(&self, limit: u32) -> fdo::Result<Vec<DbusTransferInfo>> {
        let rows = self
            .engine
            .list_transfers(limit.clamp(1, 500) as usize)
            .map_err(map_core_err)?;
        Ok(rows
            .into_iter()
            .map(|r| DbusTransferInfo {
                transfer_id: r.transfer_id,
                device_id: r.device_id,
                direction: r.direction,
                file_name: r.file_name,
                local_path: r.local_path,
                file_size: r.file_size,
                bytes_transferred: r.bytes_transferred,
                expected_sha256: r.expected_sha256,
                verified: r.verified,
                state: r.state,
                error: r.error.unwrap_or_default(),
                updated_at: r.updated_at,
            })
            .collect())
    }

    async fn dismiss_notification(&self, device_id: &str, notification_id: &str) -> fdo::Result<()> {
        self.engine
            .dismiss_notification(device_id, notification_id)
            .await
            .map_err(map_core_err)
    }

    async fn list_notifications(&self, limit: u32) -> fdo::Result<Vec<DbusNotificationInfo>> {
        let rows = self
            .engine
            .list_notifications(limit.clamp(1, 500) as usize)
            .map_err(map_core_err)?;
        Ok(rows
            .into_iter()
            .map(|r| DbusNotificationInfo {
                notification_id: r.notification_id,
                device_id: r.device_id,
                app_name: r.app_name,
                package_name: r.package_name,
                title: r.title,
                body_preview: r.body_preview.unwrap_or_default(),
                dismissed: r.dismissed,
                privacy_redacted: r.privacy_redacted,
                posted_at: r.posted_at,
            })
            .collect())
    }

    async fn request_device_status(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .request_device_status(device_id)
            .await
            .map_err(map_core_err)
    }

    async fn list_device_statuses(&self) -> fdo::Result<Vec<DbusDeviceStatus>> {
        let rows = self.engine.list_device_statuses().map_err(map_core_err)?;
        Ok(rows
            .into_iter()
            .map(|r| DbusDeviceStatus {
                device_id: r.device_id,
                online: r.online,
                battery_percent: r.battery_percent.map(|v| v as i32).unwrap_or(-1),
                charging: r.charging.unwrap_or(false),
                device_model: r.device_model.unwrap_or_default(),
                connection_state: r.connection_state,
                last_sync_unix: r.last_sync_unix,
                wifi_connected: r.wifi_connected.unwrap_or(false),
                signal_strength_dbm: r.signal_strength_dbm.unwrap_or(0),
                active_plugins: r.active_plugins,
            })
            .collect())
    }

    async fn list_sync_events(&self, limit: u32) -> fdo::Result<Vec<DbusSyncEvent>> {
        let rows = self
            .engine
            .list_sync_events(limit.clamp(1, 500) as usize)
            .map_err(map_core_err)?;
        Ok(rows
            .into_iter()
            .map(|r| DbusSyncEvent {
                event_id: r.event_id,
                source_device_id: r.source_device_id,
                destination_device_id: r.destination_device_id,
                event_type: r.event_type,
                timestamp_unix: r.timestamp_unix,
                direction: r.direction,
                status: r.status,
                summary: r.summary,
            })
            .collect())
    }

    async fn get_sync_preferences(&self, device_id: &str) -> fdo::Result<DbusSyncPreferences> {
        let dev = if device_id.trim().is_empty() {
            None
        } else {
            Some(device_id)
        };
        let p = self
            .engine
            .get_sync_preferences(dev)
            .map_err(map_core_err)?;
        Ok(DbusSyncPreferences {
            device_id: if p.device_id == GLOBAL_PREFS_DEVICE_ID {
                String::new()
            } else {
                p.device_id
            },
            clipboard_enabled: p.clipboard_enabled,
            clipboard_max_bytes: p.clipboard_max_bytes,
            file_transfer_enabled: p.file_transfer_enabled,
            download_dir: p.download_dir,
            auto_accept_files: p.auto_accept_files,
            notifications_enabled: p.notifications_enabled,
            notification_show_body: p.notification_show_body,
            notification_sync_dismiss: p.notification_sync_dismiss,
            blocked_packages: p.blocked_packages,
            device_status_enabled: p.device_status_enabled,
        })
    }

    async fn set_sync_preferences(&self, prefs: DbusSyncPreferences) -> fdo::Result<()> {
        let rec = SyncPreferencesRecord {
            device_id: if prefs.device_id.trim().is_empty() {
                GLOBAL_PREFS_DEVICE_ID.to_owned()
            } else {
                prefs.device_id
            },
            clipboard_enabled: prefs.clipboard_enabled,
            clipboard_max_bytes: prefs.clipboard_max_bytes.clamp(256, 32 * 1024),
            file_transfer_enabled: prefs.file_transfer_enabled,
            download_dir: prefs.download_dir,
            auto_accept_files: prefs.auto_accept_files,
            notifications_enabled: prefs.notifications_enabled,
            notification_show_body: prefs.notification_show_body,
            notification_sync_dismiss: prefs.notification_sync_dismiss,
            blocked_packages: prefs.blocked_packages,
            device_status_enabled: prefs.device_status_enabled,
            updated_at: 0,
        };
        self.engine
            .update_sync_preferences(rec)
            .map_err(map_core_err)
    }

    async fn get_media_state(&self, device_id: &str) -> fdo::Result<DbusMediaState> {
        let m = self.engine.get_media_state(device_id).await;
        Ok(DbusMediaState {
            device_id: device_id.to_owned(),
            supported: m.supported,
            player_name: m.player_name.unwrap_or_default(),
            title: m.title.unwrap_or_default(),
            artist: m.artist.unwrap_or_default(),
            album: m.album.unwrap_or_default(),
            playback_state: m.playback_state,
            position_ms: m.position_ms,
            duration_ms: m.duration_ms,
            can_play: m.can_play,
            can_pause: m.can_pause,
            can_next: m.can_next,
            can_previous: m.can_previous,
        })
    }

    async fn send_media_control(&self, device_id: &str, action: &str) -> fdo::Result<()> {
        self.engine
            .send_media_control(device_id, action)
            .await
            .map_err(map_core_err)
    }

    async fn request_media_state(&self, device_id: &str) -> fdo::Result<()> {
        self.engine
            .request_media_state(device_id)
            .await
            .map_err(map_core_err)
    }

    async fn get_media_volume_state(&self, device_id: &str) -> fdo::Result<DbusMediaVolumeState> {
        let m = self.engine.get_media_state(device_id).await;
        Ok(DbusMediaVolumeState {
            can_adjust_volume: m.can_adjust_volume,
            volume_percent: m.volume_percent.map(|v| v as i32).unwrap_or(-1),
        })
    }

    async fn send_media_volume(
        &self,
        device_id: &str,
        action: &str,
        value: i32,
    ) -> fdo::Result<()> {
        let opt = if value >= 0 && value <= 100 {
            Some(value as u8)
        } else {
            None
        };
        self.engine
            .send_media_volume(device_id, action, opt)
            .await
            .map_err(map_core_err)
    }

    async fn rename_device(&self, device_id: &str, new_name: &str) -> fdo::Result<()> {
        self.engine
            .rename_device(device_id, new_name)
            .await
            .map_err(map_core_err)
    }

    async fn get_clipboard_history_enabled(&self) -> fdo::Result<bool> {
        Ok(self.engine.is_clipboard_history_enabled().await)
    }

    async fn set_clipboard_history_enabled(&self, enabled: bool) -> fdo::Result<()> {
        self.engine.set_clipboard_history_enabled(enabled).await;
        Ok(())
    }

    async fn list_clipboard_history(&self) -> fdo::Result<Vec<DbusClipboardHistoryItem>> {
        Ok(self
            .engine
            .list_clipboard_history()
            .await
            .into_iter()
            .map(|(direction, text, timestamp_unix)| DbusClipboardHistoryItem {
                direction,
                text,
                timestamp_unix,
            })
            .collect())
    }

    async fn clear_clipboard_history(&self) -> fdo::Result<()> {
        self.engine.clear_clipboard_history().await;
        Ok(())
    }

    async fn share_url(&self, device_id: &str, url: &str, title: &str) -> fdo::Result<String> {
        let t = if title.trim().is_empty() {
            None
        } else {
            Some(title)
        };
        self.engine
            .share_url(device_id, url, t)
            .await
            .map_err(map_core_err)
    }

    async fn list_shared_urls(&self, limit: u32) -> fdo::Result<Vec<DbusSharedUrl>> {
        self.engine
            .list_shared_urls(limit as usize)
            .map(|rows| {
                rows.into_iter()
                    .map(|r| DbusSharedUrl {
                        event_id: r.event_id,
                        device_id: r.device_id,
                        direction: r.direction,
                        url: r.url,
                        title: r.title,
                        opened: r.opened,
                        timestamp_unix: r.timestamp_unix,
                    })
                    .collect()
            })
            .map_err(map_core_err)
    }

    async fn list_telephony_events(&self, limit: u32) -> fdo::Result<Vec<DbusTelephonyEvent>> {
        self.engine
            .list_telephony_events(limit as usize)
            .map(|rows| {
                rows.into_iter()
                    .map(|r| DbusTelephonyEvent {
                        event_id: r.event_id,
                        device_id: r.device_id,
                        kind: r.kind,
                        title: r.title,
                        body: r.body,
                        privacy_redacted: r.privacy_redacted,
                        timestamp_unix: r.timestamp_unix,
                    })
                    .collect()
            })
            .map_err(map_core_err)
    }

    async fn start_camera_stream(
        &self,
        device_id: &str,
        facing: &str,
        width: u16,
        height: u16,
        fps: u8,
        quality: u8,
    ) -> fdo::Result<String> {
        let f = if facing.trim().is_empty() { "rear" } else { facing };
        self.engine
            .start_media_stream(device_id, "camera", Some(f), width, height, fps, quality)
            .await
            .map_err(map_core_err)
    }

    async fn stop_camera_stream(&self, device_id: &str, stream_id: &str) -> fdo::Result<()> {
        self.engine
            .stop_media_stream(device_id, stream_id, "stopped by desktop")
            .await
            .map_err(map_core_err)
    }

    async fn start_screen_mirror(
        &self,
        device_id: &str,
        width: u16,
        height: u16,
        fps: u8,
        quality: u8,
    ) -> fdo::Result<String> {
        self.engine
            .start_media_stream(device_id, "screen", None, width, height, fps, quality)
            .await
            .map_err(map_core_err)
    }

    async fn stop_screen_mirror(&self, device_id: &str, stream_id: &str) -> fdo::Result<()> {
        self.engine
            .stop_media_stream(device_id, stream_id, "stopped by desktop")
            .await
            .map_err(map_core_err)
    }

    async fn list_streaming_sessions(&self) -> fdo::Result<Vec<DbusStreamingSession>> {
        Ok(self
            .engine
            .list_active_streams()
            .await
            .into_iter()
            .map(|s| DbusStreamingSession {
                stream_id: s.stream_id,
                device_id: s.device_id,
                kind: s.kind,
                active: s.active,
                width: s.width,
                height: s.height,
                target_fps: s.target_fps,
                measured_fps: s.measured_fps,
                latency_ms: s.latency_ms,
                seq: s.seq,
            })
            .collect())
    }

    async fn get_latest_stream_frame(&self, stream_id: &str) -> fdo::Result<DbusStreamFrame> {
        self.engine
            .get_latest_stream_frame(stream_id)
            .await
            .map(|(seq, width, height, latency_ms, measured_fps, jpeg_bytes)| DbusStreamFrame {
                seq,
                width,
                height,
                latency_ms,
                measured_fps,
                jpeg_bytes,
            })
            .ok_or_else(|| fdo::Error::InvalidArgs(format!("stream {stream_id} not found")))
    }

    async fn probe_virtual_camera(&self) -> fdo::Result<DbusCameraProbe> {
        let p = self.engine.probe_camera_capabilities();
        Ok(DbusCameraProbe {
            pipewire_available: p.pipewire_available,
            v4l2_devices: p.v4l2_devices,
        })
    }

    async fn request_remote_input(
        &self,
        device_id: &str,
        reason: &str,
        ttl_secs: u64,
    ) -> fdo::Result<String> {
        self.engine
            .request_remote_input(device_id, reason, ttl_secs)
            .await
            .map_err(map_core_err)
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_remote_input(
        &self,
        device_id: &str,
        session_id: &str,
        kind: &str,
        x_norm: f64,
        y_norm: f64,
        dx: f64,
        dy: f64,
        text: &str,
        key_code: &str,
    ) -> fdo::Result<()> {
        let ev = RemoteInputEventPayload {
            session_id: session_id.to_owned(),
            kind: kind.to_owned(),
            x_norm: x_norm as f32,
            y_norm: y_norm as f32,
            dx: dx as f32,
            dy: dy as f32,
            text: if text.is_empty() { None } else { Some(text.to_owned()) },
            key_code: if key_code.is_empty() { None } else { Some(key_code.to_owned()) },
        };
        self.engine
            .send_remote_input(device_id, session_id, ev)
            .await
            .map_err(map_core_err)
    }

    async fn stop_remote_input(
        &self,
        device_id: &str,
        session_id: &str,
        reason: &str,
    ) -> fdo::Result<()> {
        self.engine
            .stop_remote_input(device_id, session_id, reason)
            .await
            .map_err(map_core_err)
    }

    async fn get_remote_input_state(&self, device_id: &str) -> fdo::Result<DbusRemoteInputState> {
        let s = self.engine.get_remote_input_session(device_id).await;
        Ok(DbusRemoteInputState {
            session_id: s.session_id,
            device_id: s.device_id,
            active: s.active,
            expires_at_unix: s.expires_at_unix,
            reason: s.reason,
        })
    }

    #[zbus(signal)]
    async fn device_discovered(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        device_name: &str,
        device_type: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn device_connected(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        device_name: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn device_disconnected(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        reason: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn pairing_requested(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        device_name: &str,
        verification_code: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn transfer_started(
        emitter: &SignalEmitter<'_>,
        transfer_id: &str,
        device_id: &str,
        file_name: &str,
        total_bytes: u64,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn transfer_completed(
        emitter: &SignalEmitter<'_>,
        transfer_id: &str,
        device_id: &str,
        success: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn transfer_progress(
        emitter: &SignalEmitter<'_>,
        transfer_id: &str,
        device_id: &str,
        bytes_transferred: u64,
        total_bytes: u64,
        state: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn clipboard_updated(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        event_id: &str,
        text: &str,
        content_hash: &str,
        source_origin: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_received(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        notification_id: &str,
        app_name: &str,
        package_name: &str,
        title: &str,
        body: &str,
        posted_at: i64,
        privacy_redacted: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn notification_dismissed(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        notification_id: &str,
        reason: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn device_status_updated(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        online: bool,
        battery_percent: i32,
        charging: bool,
        device_model: &str,
        last_sync_unix: i64,
        wifi_connected: bool,
        signal_strength_dbm: i32,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn media_state_updated(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        supported: bool,
        player_name: &str,
        title: &str,
        artist: &str,
        album: &str,
        playback_state: &str,
        position_ms: u64,
        duration_ms: u64,
        can_play: bool,
        can_pause: bool,
        can_next: bool,
        can_previous: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn url_received(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        event_id: &str,
        url: &str,
        title: &str,
        require_confirmation: bool,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn telephony_event_received(
        emitter: &SignalEmitter<'_>,
        device_id: &str,
        event_id: &str,
        kind: &str,
        title: &str,
        body: &str,
        privacy_redacted: bool,
        timestamp_unix: i64,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn streaming_started(
        emitter: &SignalEmitter<'_>,
        stream_id: &str,
        device_id: &str,
        kind: &str,
        width: u16,
        height: u16,
        fps: u8,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn streaming_stopped(
        emitter: &SignalEmitter<'_>,
        stream_id: &str,
        device_id: &str,
        kind: &str,
        reason: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn stream_frame_ready(
        emitter: &SignalEmitter<'_>,
        stream_id: &str,
        device_id: &str,
        kind: &str,
        seq: u64,
        width: u16,
        height: u16,
        latency_ms: u64,
        measured_fps: f64,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn remote_input_state_changed(
        emitter: &SignalEmitter<'_>,
        session_id: &str,
        device_id: &str,
        active: bool,
        expires_at_unix: i64,
        reason: &str,
    ) -> zbus::Result<()>;
}

/// Start the D-Bus service on the user's session bus and forward [`CoreEvent`]s as D-Bus signals.
pub async fn start_dbus_service(
    engine: Arc<ConnectEngine>,
    bus_name: &str,
    mut shutdown_rx: watch::Receiver<bool>,
) -> zbus::Result<Connection> {
    let manager = ConnectManagerIpc::new(Arc::clone(&engine));
    let conn = zbus::connection::Builder::session()?
        .name(bus_name)?
        .serve_at(DBUS_OBJECT_PATH, manager)?
        .build()
        .await?;

    info!(bus_name, object_path = DBUS_OBJECT_PATH, "D-Bus service registered");

    let conn_clone = conn.clone();
    let mut events_rx = engine.subscribe_events();
    tokio::spawn(async move {
        let iface_ref = match conn_clone
            .object_server()
            .interface::<_, ConnectManagerIpc>(DBUS_OBJECT_PATH)
            .await
        {
            Ok(r) => r,
            Err(e) => {
                warn!("failed to acquire D-Bus interface reference for signals: {e}");
                return;
            }
        };

        loop {
            tokio::select! {
                changed = shutdown_rx.changed() => {
                    if changed.is_err() || *shutdown_rx.borrow() {
                        break;
                    }
                }
                evt = events_rx.recv() => {
                    match evt {
                        Ok(core_event) => {
                            let emitter = iface_ref.signal_emitter();
                            if let Err(e) = emit_core_event(emitter, core_event).await {
                                debug!("failed to emit D-Bus signal: {e}");
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                            warn!(skipped = n, "D-Bus signal forwarder lagged");
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                    }
                }
            }
        }
    });

    Ok(conn)
}

async fn emit_core_event(emitter: &SignalEmitter<'_>, event: CoreEvent) -> zbus::Result<()> {
    match event {
        CoreEvent::DeviceDiscovered { device } => {
            ConnectManagerIpc::device_discovered(
                emitter,
                &device.device_id,
                &device.device_name,
                &device.device_type.to_string(),
            )
            .await
        }
        CoreEvent::DeviceConnected {
            device_id,
            device_name,
        } => ConnectManagerIpc::device_connected(emitter, &device_id, &device_name).await,
        CoreEvent::DeviceDisconnected { device_id, reason } => {
            ConnectManagerIpc::device_disconnected(emitter, &device_id, &reason).await
        }
        CoreEvent::PairingRequested {
            device_id,
            device_name,
            verification_code,
            ..
        } => {
            ConnectManagerIpc::pairing_requested(
                emitter,
                &device_id,
                &device_name,
                &verification_code,
            )
            .await
        }
        CoreEvent::TransferStarted {
            transfer_id,
            device_id,
            file_name,
            total_bytes,
        } => {
            ConnectManagerIpc::transfer_started(
                emitter,
                &transfer_id,
                &device_id,
                &file_name,
                total_bytes,
            )
            .await
        }
        CoreEvent::TransferCompleted {
            transfer_id,
            device_id,
            success,
        } => {
            ConnectManagerIpc::transfer_completed(emitter, &transfer_id, &device_id, success).await
        }
        CoreEvent::TransferProgress {
            transfer_id,
            device_id,
            bytes_transferred,
            total_bytes,
            state,
        } => {
            ConnectManagerIpc::transfer_progress(
                emitter,
                &transfer_id,
                &device_id,
                bytes_transferred,
                total_bytes,
                &state,
            )
            .await
        }
        CoreEvent::ClipboardUpdated {
            device_id,
            event_id,
            text,
            content_hash,
            source_origin,
        } => {
            ConnectManagerIpc::clipboard_updated(
                emitter,
                &device_id,
                &event_id,
                &text,
                &content_hash,
                &source_origin,
            )
            .await
        }
        CoreEvent::NotificationReceived {
            device_id,
            notification_id,
            app_name,
            package_name,
            title,
            body,
            posted_at,
            privacy_redacted,
        } => {
            ConnectManagerIpc::notification_received(
                emitter,
                &device_id,
                &notification_id,
                &app_name,
                &package_name,
                &title,
                body.as_deref().unwrap_or(""),
                posted_at,
                privacy_redacted,
            )
            .await
        }
        CoreEvent::NotificationDismissed {
            device_id,
            notification_id,
            reason,
        } => {
            ConnectManagerIpc::notification_dismissed(
                emitter,
                &device_id,
                &notification_id,
                &reason,
            )
            .await
        }
        CoreEvent::DeviceStatusUpdated {
            device_id,
            online,
            battery_percent,
            charging,
            device_model,
            last_sync_unix,
            wifi_connected,
            signal_strength_dbm,
        } => {
            ConnectManagerIpc::device_status_updated(
                emitter,
                &device_id,
                online,
                battery_percent.map(|v| v as i32).unwrap_or(-1),
                charging.unwrap_or(false),
                device_model.as_deref().unwrap_or(""),
                last_sync_unix,
                wifi_connected.unwrap_or(false),
                signal_strength_dbm.unwrap_or(0),
            )
            .await
        }
        CoreEvent::MediaStateUpdated { device_id, state } => {
            ConnectManagerIpc::media_state_updated(
                emitter,
                &device_id,
                state.supported,
                state.player_name.as_deref().unwrap_or(""),
                state.title.as_deref().unwrap_or(""),
                state.artist.as_deref().unwrap_or(""),
                state.album.as_deref().unwrap_or(""),
                &state.playback_state,
                state.position_ms,
                state.duration_ms,
                state.can_play,
                state.can_pause,
                state.can_next,
                state.can_previous,
            )
            .await
        }
        CoreEvent::UrlShared {
            device_id,
            event_id,
            url,
            title,
            require_confirmation,
        } => {
            ConnectManagerIpc::url_received(
                emitter,
                &device_id,
                &event_id,
                &url,
                &title,
                require_confirmation,
            )
            .await
        }
        CoreEvent::TelephonyEventReceived {
            device_id,
            event_id,
            kind,
            title,
            body,
            privacy_redacted,
            timestamp_unix,
        } => {
            ConnectManagerIpc::telephony_event_received(
                emitter,
                &device_id,
                &event_id,
                &kind,
                &title,
                &body,
                privacy_redacted,
                timestamp_unix,
            )
            .await
        }
        CoreEvent::StreamingStarted {
            stream_id,
            device_id,
            kind,
            width,
            height,
            fps,
        } => {
            ConnectManagerIpc::streaming_started(
                emitter,
                &stream_id,
                &device_id,
                &kind,
                width,
                height,
                fps,
            )
            .await
        }
        CoreEvent::StreamingStopped {
            stream_id,
            device_id,
            kind,
            reason,
        } => ConnectManagerIpc::streaming_stopped(emitter, &stream_id, &device_id, &kind, &reason).await,
        CoreEvent::StreamFrameReady {
            stream_id,
            device_id,
            kind,
            seq,
            width,
            height,
            latency_ms,
            measured_fps,
        } => {
            ConnectManagerIpc::stream_frame_ready(
                emitter,
                &stream_id,
                &device_id,
                &kind,
                seq,
                width,
                height,
                latency_ms,
                measured_fps,
            )
            .await
        }
        CoreEvent::RemoteInputSessionUpdated {
            session_id,
            device_id,
            active,
            expires_at_unix,
            reason,
        } => {
            ConnectManagerIpc::remote_input_state_changed(
                emitter,
                &session_id,
                &device_id,
                active,
                expires_at_unix,
                &reason,
            )
            .await
        }
        CoreEvent::DevicePaired { .. }
        | CoreEvent::DeviceUnpaired { .. }
        | CoreEvent::DeviceRenamed { .. }
        | CoreEvent::PluginStateChanged { .. } => Ok(()),
    }
}

fn map_core_err(err: CoreError) -> fdo::Error {
    match err {
        CoreError::DeviceNotFound(msg) => fdo::Error::InvalidArgs(format!("device not found: {msg}")),
        CoreError::PluginNotFound(msg) => fdo::Error::InvalidArgs(format!("plugin not found: {msg}")),
        CoreError::Validation(msg) => fdo::Error::InvalidArgs(msg),
        CoreError::PermissionDenied(msg) => fdo::Error::AccessDenied(msg),
        CoreError::PairingFailed(msg) => fdo::Error::AccessDenied(format!("pairing failed: {msg}")),
        CoreError::ConnectionRejected(msg) => fdo::Error::AuthFailed(format!("connection rejected: {msg}")),
        CoreError::Timeout(msg) => fdo::Error::TimedOut(msg),
        other => fdo::Error::Failed(other.to_string()),
    }
}
