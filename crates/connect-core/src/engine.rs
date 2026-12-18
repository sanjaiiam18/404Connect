use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chrono::Utc;
use connect_device::{ConnectionState, DeviceRecord, DeviceRegistry};
use connect_discovery::{
    udp::active_ipv4_addrs, DiscoveredPeer, DiscoveryConfig, DiscoveryHandle, DiscoveryService,
};
use connect_protocol::{
    BinaryStreamHeader, ClipboardAckPayload, ClipboardSyncRequestPayload, ClipboardUpdatePayload,
    DeviceStatusPayload, DeviceStatusRequestPayload, DeviceStatusUpdatePayload, DisconnectPayload,
    FileTransferAcceptPayload, FileTransferCancelPayload, FileTransferCompletePayload,
    FileTransferProgressPayload, FileTransferRejectPayload, FileTransferRequestPayload,
    HeartbeatPayload, IdentityPayload, MediaControlPayload, MediaFrameHeader, MediaMetadataPayload,
    MediaRequestPayload, MediaStreamHeader, NotificationAckPayload, NotificationCreatedPayload,
    NotificationDismissPayload, Packet, PacketType, PairAcceptPayload, PairRejectPayload,
    PairRequestPayload, RemoteInputConsentPayload, RemoteInputEventPayload,
    RemoteInputRequestPayload, RemoteInputStopPayload, StreamControlPayload, StreamStatusPayload,
    SyncEventAckPayload, SyncEventErrorPayload, TelephonyCallEventPayload,
    TelephonySmsEventPayload, BINARY_FLAG_PULL, BINARY_FLAG_PUSH, BINARY_STREAM_HEADER_LEN,
    BINARY_STREAM_MAGIC, MEDIA_FRAME_HEADER_LEN, MEDIA_KIND_CAMERA,
    MEDIA_STREAM_HEADER_LEN, MEDIA_STREAM_MAGIC, PROTOCOL_VERSION,
};
use connect_protocol::BrowserUrlSharePayload;
use connect_security::{
    build_client_config, build_server_config, compute_verification_code, generate_challenge,
    pairing_transcript, sha256_hex, verify_cert_signature, DeviceIdentity, PairingChallengeStore,
    PairingQrPayload, PendingPairing, TrustStatus, TrustStore, XdgPaths, PAIRING_CHALLENGE_TTL_SECS,
};
use rustls_pki_types::ServerName;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc, watch, RwLock};
use tokio::time;
use tokio_rustls::{TlsAcceptor, TlsConnector, TlsStream};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::clipboard::{
    ClipboardAdapter, ClipboardSyncCoordinator, MemoryClipboardAdapter, SystemClipboardAdapter,
};
use crate::config::CoreConfig;
use crate::device_status::collect_local_device_status;
use crate::error::CoreError;
use crate::events::CoreEvent;
use crate::file_transfer::FileTransferService;
use crate::notifications::{
    DbusNotificationPresenter, MemoryNotificationPresenter, NotificationPresenter,
    NotificationSyncService,
};
use crate::plugin::{PluginManager, PluginStatus};
use crate::streaming::{
    probe_linux_camera_capabilities, ActiveMediaStream, LinuxCameraProbe, RemoteInputSession,
    StreamSessionSummary,
};
use crate::sync_store::{
    ClipboardEventRecord, DeviceStatusRecord, NotificationRecord, SharedUrlRecord,
    SyncEventRecord, SyncPreferencesRecord, SyncStore, TelephonyEventRecord, TransferRecord,
    GLOBAL_PREFS_DEVICE_ID,
};
use crate::transport::{read_packet, read_packet_with_len_prefix, write_packet};

/// High-level daemon status snapshot exposed via D-Bus and diagnostics.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectionStatusSummary {
    pub device_id: String,
    pub device_name: String,
    pub cert_fingerprint: String,
    pub tcp_port: u16,
    pub udp_port: u16,
    pub total_known_devices: usize,
    pub paired_devices: usize,
    pub connected_devices: usize,
    pub enabled_plugins: Vec<String>,
}

enum SessionCommand {
    Send(Packet),
    Close(String),
}

#[derive(Clone)]
struct ActiveSession {
    tx: mpsc::Sender<SessionCommand>,
    peer_fingerprint: String,
    peer_name: String,
    peer_type: connect_protocol::DeviceType,
    peer_capabilities: Vec<String>,
    peer_addr: Option<SocketAddr>,
    trusted: bool,
}

/// Main 404 Connect core engine orchestrating discovery, mTLS transport, pairing,
/// device registry, SQLite trust persistence, synchronization engine, and plugins.
pub struct ConnectEngine {
    config: CoreConfig,
    paths: XdgPaths,
    identity: Arc<DeviceIdentity>,
    trust_store: Arc<TrustStore>,
    sync_store: Arc<SyncStore>,
    clipboard: Arc<ClipboardSyncCoordinator>,
    file_transfer: Arc<FileTransferService>,
    notifications: Arc<NotificationSyncService>,
    registry: Arc<DeviceRegistry>,
    challenges: Arc<PairingChallengeStore>,
    plugins: Arc<PluginManager>,
    events_tx: broadcast::Sender<CoreEvent>,
    sessions: Arc<RwLock<HashMap<String, ActiveSession>>>,
    media_states: Arc<RwLock<HashMap<String, MediaMetadataPayload>>>,
    active_streams: Arc<RwLock<HashMap<String, ActiveMediaStream>>>,
    remote_input_sessions: Arc<RwLock<HashMap<String, RemoteInputSession>>>,
    clipboard_history_enabled: Arc<RwLock<bool>>,
    clipboard_history: Arc<RwLock<Vec<(String, String, i64)>>>,
    discovery_handle: DiscoveryHandle,
    tcp_port: u16,
    udp_port: u16,
    shutdown_tx: watch::Sender<bool>,
}

impl ConnectEngine {
    /// Start the core engine: load/generate identity, seed paired devices from SQLite,
    /// start mTLS TCP listener, discovery service, and background maintenance tasks.
    pub async fn start(config: CoreConfig) -> Result<Arc<Self>, CoreError> {
        let paths = match &config.paths {
            Some(p) => p.clone(),
            None => XdgPaths::resolve()?,
        };
        paths.ensure_dirs()?;

        let identity = Arc::new(DeviceIdentity::load_or_create(
            &paths,
            config.device_name.as_deref(),
            config.device_type,
        )?);
        let trust_store = Arc::new(TrustStore::open(paths.trust_db_path())?);
        let sync_store = Arc::new(SyncStore::open(
            paths.sync_db_path(),
            paths.default_download_dir(),
        )?);
        let _ = sync_store.prune_expired_events(7 * 24 * 3600);
        let clip_adapter: Arc<dyn ClipboardAdapter> = if config.use_memory_sync_adapters {
            Arc::new(MemoryClipboardAdapter::new())
        } else {
            Arc::new(SystemClipboardAdapter)
        };
        let clipboard = Arc::new(ClipboardSyncCoordinator::new(clip_adapter));
        let file_transfer = Arc::new(FileTransferService::new(Arc::clone(&sync_store)));
        let notif_presenter: Arc<dyn NotificationPresenter> = if config.use_memory_sync_adapters {
            Arc::new(MemoryNotificationPresenter::new())
        } else {
            Arc::new(DbusNotificationPresenter)
        };
        let notifications = Arc::new(NotificationSyncService::new(
            Arc::clone(&sync_store),
            notif_presenter,
            paths.cache_dir.join("notif-icons"),
        ));
        let registry = Arc::new(DeviceRegistry::new());
        let challenges = Arc::new(PairingChallengeStore::new());
        let plugins = Arc::new(PluginManager::new(&config.enabled_plugins));
        let (events_tx, _) = broadcast::channel(256);
        let (shutdown_tx, shutdown_rx) = watch::channel(false);

        // Seed known paired devices from persistent SQLite storage.
        let persisted = trust_store.list_trusted()?;
        let seeded: Vec<DeviceRecord> = persisted
            .into_iter()
            .map(|r| DeviceRecord {
                device_id: r.device_id,
                device_name: r.device_name,
                device_type: r.device_type,
                connection_state: ConnectionState::Disconnected,
                last_seen: chrono::DateTime::from_timestamp(r.last_seen, 0)
                    .unwrap_or_else(Utc::now),
                paired: true,
                revoked: r.revoked,
                capabilities: r.capabilities,
                cert_fingerprint: Some(r.cert_fingerprint),
                addresses: Vec::new(),
            })
            .collect();
        registry.seed_paired(seeded).await;

        // Bind TCP listener for mTLS control connections.
        let listener = TcpListener::bind(config.tcp_bind_addr).await?;
        let tcp_port = listener.local_addr()?.port();

        let local_identity_payload = IdentityPayload {
            device_id: identity.device_id().to_owned(),
            device_name: identity.device_name().to_owned(),
            device_type: identity.device_type(),
            protocol_version: PROTOCOL_VERSION,
            tcp_port,
            cert_fingerprint: identity.cert_fingerprint().to_owned(),
            capabilities: plugins.enabled_capabilities().await,
        };

        let (peer_tx, mut peer_rx) = mpsc::channel::<DiscoveredPeer>(128);
        let discovery_cfg = DiscoveryConfig {
            udp_bind_addr: config.udp_bind_addr,
            enable_mdns: config.enable_mdns,
            enable_multicast: config.enable_multicast,
            announce_interval: Duration::from_secs(config.discovery_interval_secs.max(1)),
            dedupe_window: Duration::from_secs(2),
            extra_targets: config.discovery_extra_targets.clone(),
        };
        let discovery_handle = DiscoveryService::start(
            discovery_cfg,
            local_identity_payload,
            peer_tx,
            shutdown_rx.clone(),
        )
        .await?;
        let udp_port = discovery_handle.local_udp_port();

        let engine = Arc::new(Self {
            config: config.clone(),
            paths,
            identity: Arc::clone(&identity),
            trust_store,
            sync_store,
            clipboard,
            file_transfer,
            notifications,
            registry,
            challenges,
            plugins,
            events_tx,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            media_states: Arc::new(RwLock::new(HashMap::new())),
            active_streams: Arc::new(RwLock::new(HashMap::new())),
            remote_input_sessions: Arc::new(RwLock::new(HashMap::new())),
            clipboard_history_enabled: Arc::new(RwLock::new(false)),
            clipboard_history: Arc::new(RwLock::new(Vec::new())),
            discovery_handle,
            tcp_port,
            udp_port,
            shutdown_tx,
        });

        info!(
            device_id = %engine.identity.device_id(),
            device_name = %engine.identity.device_name(),
            tcp_port = engine.tcp_port,
            udp_port = engine.udp_port,
            "404 Connect core engine started"
        );

        // Spawn inbound mTLS TCP accept loop.
        {
            let eng = Arc::clone(&engine);
            let mut sd = shutdown_rx.clone();
            let server_cfg = build_server_config(&eng.identity)?;
            let acceptor = TlsAcceptor::from(server_cfg);
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        changed = sd.changed() => {
                            if changed.is_err() || *sd.borrow() {
                                break;
                            }
                        }
                        accepted = listener.accept() => {
                            match accepted {
                                Ok((tcp_stream, remote_addr)) => {
                                    let _ = tcp_stream.set_nodelay(true);
                                    let eng_conn = Arc::clone(&eng);
                                    let acc = acceptor.clone();
                                    tokio::spawn(async move {
                                        if let Err(e) = eng_conn.handle_inbound_tcp(tcp_stream, remote_addr, acc).await {
                                            warn!(%remote_addr, "inbound mTLS session ended: {e}");
                                        }
                                    });
                                }
                                Err(e) => {
                                    warn!("TCP accept error: {e}");
                                    time::sleep(Duration::from_millis(100)).await;
                                }
                            }
                        }
                    }
                }
            });
        }

        // Spawn discovery event processor (updates registry + auto-reconnects trusted devices).
        {
            let eng = Arc::clone(&engine);
            let mut sd = shutdown_rx.clone();
            tokio::spawn(async move {
                loop {
                    tokio::select! {
                        changed = sd.changed() => {
                            if changed.is_err() || *sd.borrow() {
                                break;
                            }
                        }
                        maybe_peer = peer_rx.recv() => {
                            let Some(peer) = maybe_peer else { break };
                            eng.handle_discovered_peer(peer).await;
                        }
                    }
                }
            });
        }

        // Spawn periodic discovery expiration & trusted reconnect maintenance task.
        {
            let eng = Arc::clone(&engine);
            let mut sd = shutdown_rx.clone();
            let ttl = chrono::Duration::seconds(config.discovery_ttl_secs as i64);
            let tick_dur = Duration::from_secs(config.reconnect_interval_secs.max(2));
            tokio::spawn(async move {
                let mut ticker = time::interval(tick_dur);
                loop {
                    tokio::select! {
                        changed = sd.changed() => {
                            if changed.is_err() || *sd.borrow() {
                                break;
                            }
                        }
                        _ = ticker.tick() => {
                            let expired = eng.registry.expire_stale(ttl).await;
                            for dev in expired {
                                debug!(device_id = %dev.device_id, "discovered device expired");
                            }
                            let _ = eng.notifications.expire_old(24 * 3600);
                        }
                    }
                }
            });
        }

        // Spawn desktop clipboard monitor & D-Bus NotificationClosed listener when running live.
        if !config.use_memory_sync_adapters {
            let eng_clip = Arc::clone(&engine);
            let mut sd_clip = shutdown_rx.clone();
            tokio::spawn(async move {
                let mut ticker = time::interval(Duration::from_millis(1200));
                loop {
                    tokio::select! {
                        changed = sd_clip.changed() => {
                            if changed.is_err() || *sd_clip.borrow() {
                                break;
                            }
                        }
                        _ = ticker.tick() => {
                            if !eng_clip.plugins.is_enabled("clipboard").await {
                                continue;
                            }
                            let has_sessions = !eng_clip.sessions.read().await.is_empty();
                            if !has_sessions {
                                continue;
                            }
                            let max_bytes = eng_clip
                                .sync_store
                                .get_preferences(GLOBAL_PREFS_DEVICE_ID)
                                .map(|p| p.clipboard_max_bytes as usize)
                                .unwrap_or(32 * 1024);
                            if let Ok(Some(payload)) = eng_clip.clipboard.poll_once(max_bytes).await {
                                let _ = eng_clip.broadcast_clipboard_payload(None, payload).await;
                            }
                        }
                    }
                }
            });

            let eng_notif = Arc::clone(&engine);
            let sd_notif = shutdown_rx;
            tokio::spawn(async move {
                eng_notif.run_dbus_notification_closed_listener(sd_notif).await;
            });
        }

        Ok(engine)
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<CoreEvent> {
        self.events_tx.subscribe()
    }

    pub fn identity(&self) -> &DeviceIdentity {
        &self.identity
    }

    pub fn sync_store(&self) -> &Arc<SyncStore> {
        &self.sync_store
    }

    pub fn clipboard(&self) -> &Arc<ClipboardSyncCoordinator> {
        &self.clipboard
    }

    pub fn file_transfer(&self) -> &Arc<FileTransferService> {
        &self.file_transfer
    }

    pub fn notifications(&self) -> &Arc<NotificationSyncService> {
        &self.notifications
    }

    pub fn tcp_port(&self) -> u16 {
        self.tcp_port
    }

    pub fn udp_port(&self) -> u16 {
        self.udp_port
    }

    pub fn paths(&self) -> &XdgPaths {
        &self.paths
    }

    pub async fn get_devices(&self) -> Vec<DeviceRecord> {
        self.registry.list().await
    }

    pub fn trigger_discovery(&self) {
        self.discovery_handle.trigger_probe();
    }

    pub async fn send_clipboard(
        &self,
        target_device_id: Option<&str>,
        text: &str,
    ) -> Result<String, CoreError> {
        if !self.plugins.is_enabled("clipboard").await {
            return Err(CoreError::PermissionDenied(
                "clipboard plugin is disabled".into(),
            ));
        }
        let max_bytes = self
            .sync_store
            .get_preferences(target_device_id.unwrap_or(GLOBAL_PREFS_DEVICE_ID))?
            .clipboard_max_bytes as usize;
        let payload = self
            .clipboard
            .prepare_outbound(text, max_bytes, "user", false)?
            .ok_or_else(|| CoreError::Validation("clipboard update skipped (empty or loop echo)".into()))?;
        self.record_opt_in_clipboard_history("outbound", &payload.text, Utc::now().timestamp())
            .await;
        let event_id = payload.event_id.clone();
        self.broadcast_clipboard_payload(target_device_id, payload)
            .await?;
        Ok(event_id)
    }

    async fn broadcast_clipboard_payload(
        &self,
        target_device_id: Option<&str>,
        payload: ClipboardUpdatePayload,
    ) -> Result<(), CoreError> {
        let targets: Vec<String> = match target_device_id {
            Some(id) => vec![id.to_owned()],
            None => self
                .sessions
                .read()
                .await
                .iter()
                .filter(|(_, s)| s.trusted)
                .map(|(id, _)| id.clone())
                .collect(),
        };

        let now = Utc::now().timestamp();
        for peer_id in targets {
            let prefs = self.sync_store.get_preferences(&peer_id)?;
            if !prefs.clipboard_enabled || payload.byte_len > prefs.clipboard_max_bytes as usize {
                continue;
            }
            let per_target_payload = ClipboardUpdatePayload {
                event_id: Uuid::new_v4().to_string(),
                ..payload.clone()
            };
            let is_connected = self
                .sessions
                .read()
                .await
                .get(&peer_id)
                .map(|s| s.trusted)
                .unwrap_or(false);
            if !is_connected {
                self.clipboard.queue_deferred(&peer_id, per_target_payload);
                continue;
            }

            let pkt = Packet::new_sync(
                PacketType::ClipboardUpdate,
                self.identity.device_id(),
                &peer_id,
                &per_target_payload,
            )?;
            if self.send_to_session(&peer_id, pkt).await.is_ok() {
                let _ = self.sync_store.record_clipboard_event(&ClipboardEventRecord {
                    event_id: per_target_payload.event_id.clone(),
                    device_id: peer_id.clone(),
                    direction: "outbound".into(),
                    content_hash: per_target_payload.content_hash.clone(),
                    byte_len: per_target_payload.byte_len as u64,
                    source_origin: per_target_payload.source_origin.clone(),
                    applied: true,
                    timestamp_unix: now,
                });
                let _ = self.sync_store.record_sync_event(&SyncEventRecord {
                    event_id: per_target_payload.event_id,
                    source_device_id: self.identity.device_id().to_owned(),
                    destination_device_id: peer_id,
                    event_type: PacketType::ClipboardUpdate.as_str().into(),
                    timestamp_unix: now,
                    direction: "outbound".into(),
                    status: "sent".into(),
                    summary: format!("{} bytes", per_target_payload.byte_len),
                    created_at: now,
                });
            }
        }
        Ok(())
    }

    pub async fn request_clipboard_sync(&self, device_id: &str) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("clipboard").await {
            return Err(CoreError::PermissionDenied("clipboard plugin disabled".into()));
        }
        let req = ClipboardSyncRequestPayload {
            event_id: Uuid::new_v4().to_string(),
            reason: "manual".into(),
        };
        let pkt = Packet::new_sync(
            PacketType::ClipboardSyncRequest,
            self.identity.device_id(),
            device_id,
            &req,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn send_files(
        self: &Arc<Self>,
        device_id: &str,
        file_paths: &[PathBuf],
    ) -> Result<Vec<String>, CoreError> {
        if file_paths.is_empty() {
            return Err(CoreError::Validation("no files provided".into()));
        }
        if !self.plugins.is_enabled("file_transfer").await {
            return Err(CoreError::PermissionDenied(
                "file_transfer plugin is disabled".into(),
            ));
        }
        let prefs = self.sync_store.get_preferences(device_id)?;
        if !prefs.file_transfer_enabled {
            return Err(CoreError::PermissionDenied(
                "file transfer disabled for this device".into(),
            ));
        }
        let sess = self
            .sessions
            .read()
            .await
            .get(device_id)
            .cloned()
            .filter(|s| s.trusted)
            .ok_or_else(|| CoreError::DeviceNotFound(format!("device {device_id} not connected")))?;
        let _ = sess;

        let batch_id = if file_paths.len() > 1 {
            Some(Uuid::new_v4().to_string())
        } else {
            None
        };

        let mut transfer_ids = Vec::with_capacity(file_paths.len());
        for path in file_paths {
            let (req, pending) = self.file_transfer.prepare_outbound(
                device_id,
                path,
                self.tcp_port,
                batch_id.clone(),
                "pull",
            )?;
            let pkt = Packet::new_sync(
                PacketType::FileTransferRequest,
                self.identity.device_id(),
                device_id,
                &req,
            )?;
            self.send_to_session(device_id, pkt).await?;
            let _ = self.events_tx.send(CoreEvent::TransferStarted {
                transfer_id: pending.transfer_id.clone(),
                device_id: device_id.to_owned(),
                file_name: pending.file_name,
                total_bytes: pending.file_size,
            });
            transfer_ids.push(pending.transfer_id);
        }
        Ok(transfer_ids)
    }

    pub async fn pause_transfer(&self, transfer_id: &str) -> Result<(), CoreError> {
        let rec = self
            .sync_store
            .get_transfer(transfer_id)?
            .ok_or_else(|| CoreError::Validation(format!("transfer not found: {transfer_id}")))?;
        let cancel = FileTransferCancelPayload {
            transfer_id: transfer_id.to_owned(),
            reason: "paused by user".into(),
            pause_only: true,
        };
        self.file_transfer.handle_cancel(&cancel)?;
        let _ = self.events_tx.send(CoreEvent::TransferProgress {
            transfer_id: transfer_id.to_owned(),
            device_id: rec.device_id.clone(),
            bytes_transferred: rec.bytes_transferred,
            total_bytes: rec.file_size,
            state: "paused".into(),
        });
        let pkt = Packet::new_sync(
            PacketType::FileTransferCancel,
            self.identity.device_id(),
            &rec.device_id,
            &cancel,
        )?;
        let _ = self.send_to_session(&rec.device_id, pkt).await;
        Ok(())
    }

    pub async fn resume_transfer(self: &Arc<Self>, transfer_id: &str) -> Result<(), CoreError> {
        let rec = self
            .sync_store
            .get_transfer(transfer_id)?
            .ok_or_else(|| CoreError::Validation(format!("transfer not found: {transfer_id}")))?;
        if rec.direction != "outbound" {
            return Err(CoreError::Validation(
                "inbound transfers resume when sender re-requests".into(),
            ));
        }
        let (req, _) = self
            .file_transfer
            .prepare_resume_outbound(transfer_id, self.tcp_port)?;
        let pkt = Packet::new_sync(
            PacketType::FileTransferRequest,
            self.identity.device_id(),
            &rec.device_id,
            &req,
        )?;
        self.send_to_session(&rec.device_id, pkt).await?;
        let _ = self.events_tx.send(CoreEvent::TransferProgress {
            transfer_id: transfer_id.to_owned(),
            device_id: rec.device_id,
            bytes_transferred: rec.bytes_transferred,
            total_bytes: rec.file_size,
            state: "active".into(),
        });
        Ok(())
    }

    pub async fn cancel_transfer(&self, transfer_id: &str, reason: &str) -> Result<(), CoreError> {
        let rec = self
            .sync_store
            .get_transfer(transfer_id)?
            .ok_or_else(|| CoreError::Validation(format!("transfer not found: {transfer_id}")))?;
        let cancel = FileTransferCancelPayload {
            transfer_id: transfer_id.to_owned(),
            reason: reason.to_owned(),
            pause_only: false,
        };
        self.file_transfer.handle_cancel(&cancel)?;
        let _ = self.events_tx.send(CoreEvent::TransferCompleted {
            transfer_id: transfer_id.to_owned(),
            device_id: rec.device_id.clone(),
            success: false,
        });
        let pkt = Packet::new_sync(
            PacketType::FileTransferCancel,
            self.identity.device_id(),
            &rec.device_id,
            &cancel,
        )?;
        let _ = self.send_to_session(&rec.device_id, pkt).await;
        Ok(())
    }

    pub async fn dismiss_notification(
        &self,
        device_id: &str,
        notification_id: &str,
    ) -> Result<(), CoreError> {
        let _ = self
            .notifications
            .dismiss_locally(device_id, notification_id)
            .await?;
        let _ = self.events_tx.send(CoreEvent::NotificationDismissed {
            device_id: device_id.to_owned(),
            notification_id: notification_id.to_owned(),
            reason: "dismissed_on_desktop".into(),
        });
        let prefs = self.sync_store.get_preferences(device_id)?;
        if prefs.notification_sync_dismiss {
            let dismiss = NotificationDismissPayload {
                notification_id: notification_id.to_owned(),
                package_name: None,
                dismissed_by_device_id: self.identity.device_id().to_owned(),
                reason: "dismissed_on_desktop".into(),
            };
            let pkt = Packet::new_sync(
                PacketType::NotificationDismiss,
                self.identity.device_id(),
                device_id,
                &dismiss,
            )?;
            let _ = self.send_to_session(device_id, pkt).await;
        }
        Ok(())
    }

    pub async fn request_device_status(&self, device_id: &str) -> Result<(), CoreError> {
        let req = DeviceStatusRequestPayload {
            request_id: Uuid::new_v4().to_string(),
        };
        let pkt = Packet::new_sync(
            PacketType::DeviceStatusRequest,
            self.identity.device_id(),
            device_id,
            &req,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn broadcast_local_device_status(&self) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("battery").await {
            return Ok(());
        }
        let status = collect_local_device_status(self.plugins.enabled_capabilities().await);
        let peer_ids: Vec<String> = self
            .sessions
            .read()
            .await
            .iter()
            .filter(|(_, s)| s.trusted)
            .map(|(id, _)| id.clone())
            .collect();
        for peer_id in peer_ids {
            let pkt = Packet::new_sync(
                PacketType::DeviceStatusUpdate,
                self.identity.device_id(),
                &peer_id,
                &status,
            )?;
            let _ = self.send_to_session(&peer_id, pkt).await;
        }
        Ok(())
    }

    pub fn get_sync_preferences(&self, device_id: Option<&str>) -> Result<SyncPreferencesRecord, CoreError> {
        self.sync_store
            .get_preferences(device_id.unwrap_or(GLOBAL_PREFS_DEVICE_ID))
    }

    pub fn update_sync_preferences(&self, prefs: SyncPreferencesRecord) -> Result<(), CoreError> {
        self.sync_store.save_preferences(&prefs)
    }

    pub fn list_transfers(&self, limit: usize) -> Result<Vec<TransferRecord>, CoreError> {
        self.sync_store.list_transfers(limit)
    }

    pub fn list_notifications(&self, limit: usize) -> Result<Vec<NotificationRecord>, CoreError> {
        self.sync_store.list_notifications(limit)
    }

    pub fn list_sync_events(&self, limit: usize) -> Result<Vec<SyncEventRecord>, CoreError> {
        self.sync_store.list_sync_events(limit)
    }

    pub fn list_device_statuses(&self) -> Result<Vec<DeviceStatusRecord>, CoreError> {
        self.sync_store.list_device_statuses()
    }

    pub async fn get_media_state(&self, device_id: &str) -> MediaMetadataPayload {
        self.media_states
            .read()
            .await
            .get(device_id)
            .cloned()
            .unwrap_or_default()
    }

    pub async fn publish_media_state(
        &self,
        device_id: &str,
        media: &MediaMetadataPayload,
    ) -> Result<(), CoreError> {
        let pkt = Packet::new_sync(
            PacketType::MediaMetadata,
            self.identity.device_id(),
            device_id,
            media,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn request_media_state(&self, device_id: &str) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("media").await {
            return Err(CoreError::PermissionDenied("media plugin is disabled".into()));
        }
        let req = MediaRequestPayload {
            request_id: Uuid::new_v4().to_string(),
        };
        let pkt = Packet::new_sync(
            PacketType::MediaRequest,
            self.identity.device_id(),
            device_id,
            &req,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn send_media_control(&self, device_id: &str, action: &str) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("media").await {
            return Err(CoreError::PermissionDenied("media plugin is disabled".into()));
        }
        let ctrl = MediaControlPayload {
            action: action.to_owned(),
            value: None,
        };
        ctrl.validate()?;
        let state = self.get_media_state(device_id).await;
        if !state.supported {
            return Err(CoreError::PermissionDenied(
                "remote device has no active supported media session".into(),
            ));
        }
        let allowed = match action {
            "play" => state.can_play,
            "pause" => state.can_pause,
            "play_pause" => state.can_play || state.can_pause,
            "next" => state.can_next,
            "previous" => state.can_previous,
            "stop" => state.can_pause || state.can_play,
            "volume_up" | "volume_down" | "volume_set" => state.can_adjust_volume,
            _ => false,
        };
        if !allowed {
            return Err(CoreError::PermissionDenied(format!(
                "media action '{action}' is not supported by active Android media session"
            )));
        }
        let pkt = Packet::new_sync(
            PacketType::MediaControl,
            self.identity.device_id(),
            device_id,
            &MediaControlPayload {
                action: action.to_owned(),
                value: ctrl.value,
            },
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn send_media_volume(&self, device_id: &str, action: &str, value: Option<u8>) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("media").await {
            return Err(CoreError::PermissionDenied("media plugin is disabled".into()));
        }
        let ctrl = MediaControlPayload {
            action: action.to_owned(),
            value,
        };
        ctrl.validate()?;
        let state = self.get_media_state(device_id).await;
        if !state.supported || !state.can_adjust_volume {
            return Err(CoreError::PermissionDenied(
                "remote device does not expose volume control".into(),
            ));
        }
        let pkt = Packet::new_sync(
            PacketType::MediaControl,
            self.identity.device_id(),
            device_id,
            &ctrl,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn rename_device(&self, device_id: &str, new_name: &str) -> Result<(), CoreError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(CoreError::Validation(
                "device name must be 1..=64 characters".into(),
            ));
        }
        self.trust_store.rename_device(device_id, trimmed)?;
        self.registry.rename_device(device_id, trimmed).await;
        let _ = self.events_tx.send(CoreEvent::DeviceRenamed {
            device_id: device_id.to_owned(),
            new_name: trimmed.to_owned(),
        });
        Ok(())
    }

    async fn record_opt_in_clipboard_history(&self, direction: &str, text: &str, ts: i64) {
        if !*self.clipboard_history_enabled.read().await {
            return;
        }
        let mut hist = self.clipboard_history.write().await;
        hist.insert(0, (direction.to_owned(), text.to_owned(), ts));
        hist.truncate(25);
    }

    pub async fn is_clipboard_history_enabled(&self) -> bool {
        *self.clipboard_history_enabled.read().await
    }

    pub async fn set_clipboard_history_enabled(&self, enabled: bool) {
        *self.clipboard_history_enabled.write().await = enabled;
        if !enabled {
            self.clipboard_history.write().await.clear();
        }
    }

    pub async fn list_clipboard_history(&self) -> Vec<(String, String, i64)> {
        self.clipboard_history.read().await.clone()
    }

    pub async fn clear_clipboard_history(&self) {
        self.clipboard_history.write().await.clear();
    }

    pub async fn share_url(
        &self,
        device_id: &str,
        url: &str,
        title: Option<&str>,
    ) -> Result<String, CoreError> {
        if !self.plugins.is_enabled("browser").await {
            return Err(CoreError::PermissionDenied("browser plugin is disabled".into()));
        }
        let event_id = Uuid::new_v4().to_string();
        let payload = BrowserUrlSharePayload {
            event_id: event_id.clone(),
            url: url.trim().to_owned(),
            title: title.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()),
            require_confirmation: true,
        };
        payload.validate()?;
        let pkt = Packet::new_sync(
            PacketType::BrowserUrlShare,
            self.identity.device_id(),
            device_id,
            &payload,
        )?;
        self.send_to_session(device_id, pkt).await?;
        let now = Utc::now().timestamp();
        let _ = self.sync_store.record_shared_url(&SharedUrlRecord {
            event_id: event_id.clone(),
            device_id: device_id.to_owned(),
            direction: "outbound".into(),
            url: payload.url.clone(),
            title: payload.title.clone().unwrap_or_default(),
            opened: false,
            timestamp_unix: now,
        });
        Ok(event_id)
    }

    pub fn list_shared_urls(&self, limit: usize) -> Result<Vec<SharedUrlRecord>, CoreError> {
        self.sync_store.list_shared_urls(limit)
    }

    pub fn list_telephony_events(&self, limit: usize) -> Result<Vec<TelephonyEventRecord>, CoreError> {
        self.sync_store.list_telephony_events(limit)
    }

    pub fn probe_camera_capabilities(&self) -> LinuxCameraProbe {
        probe_linux_camera_capabilities()
    }

    pub async fn start_media_stream(
        &self,
        device_id: &str,
        kind: &str,
        camera_facing: Option<&str>,
        width: u16,
        height: u16,
        fps: u8,
        quality: u8,
    ) -> Result<String, CoreError> {
        let plugin_name = if kind == "camera" { "camera" } else { "screen_mirror" };
        if !self.plugins.is_enabled(plugin_name).await {
            return Err(CoreError::PermissionDenied(format!("{plugin_name} plugin is disabled")));
        }
        let stream_id = Uuid::new_v4().to_string();
        let req = StreamControlPayload {
            stream_id: stream_id.clone(),
            kind: kind.to_owned(),
            camera_facing: camera_facing.map(|s| s.to_owned()),
            width,
            height,
            fps,
            quality,
            codec: "mjpeg".into(),
        };
        req.validate()?;
        let pkt = Packet::new_sync(
            PacketType::StreamStart,
            self.identity.device_id(),
            device_id,
            &req,
        )?;
        self.send_to_session(device_id, pkt).await?;
        let now = Utc::now().timestamp();
        self.active_streams.write().await.insert(
            stream_id.clone(),
            ActiveMediaStream {
                stream_id: stream_id.clone(),
                device_id: device_id.to_owned(),
                kind: kind.to_owned(),
                active: true,
                width,
                height,
                target_fps: fps,
                seq: 0,
                latency_ms: 0,
                measured_fps: 0.0,
                total_frames: 0,
                total_bytes: 0,
                started_at_unix: now,
                latest_jpeg: Vec::new(),
            },
        );
        let _ = self.events_tx.send(CoreEvent::StreamingStarted {
            stream_id: stream_id.clone(),
            device_id: device_id.to_owned(),
            kind: kind.to_owned(),
            width,
            height,
            fps,
        });
        Ok(stream_id)
    }

    pub async fn stop_media_stream(
        &self,
        device_id: &str,
        stream_id: &str,
        reason: &str,
    ) -> Result<(), CoreError> {
        let kind = {
            let mut guard = self.active_streams.write().await;
            guard
                .remove(stream_id)
                .map(|s| s.kind)
                .unwrap_or_else(|| "camera".into())
        };
        let status = StreamStatusPayload {
            stream_id: stream_id.to_owned(),
            kind: kind.clone(),
            active: false,
            width: 0,
            height: 0,
            fps: 0,
            reason: Some(reason.to_owned()),
        };
        if let Ok(pkt) = Packet::new_sync(
            PacketType::StreamStop,
            self.identity.device_id(),
            device_id,
            &status,
        ) {
            let _ = self.send_to_session(device_id, pkt).await;
        }
        let _ = self.events_tx.send(CoreEvent::StreamingStopped {
            stream_id: stream_id.to_owned(),
            device_id: device_id.to_owned(),
            kind,
            reason: reason.to_owned(),
        });
        Ok(())
    }

    pub async fn list_active_streams(&self) -> Vec<StreamSessionSummary> {
        self.active_streams
            .read()
            .await
            .values()
            .map(|s| StreamSessionSummary {
                stream_id: s.stream_id.clone(),
                device_id: s.device_id.clone(),
                kind: s.kind.clone(),
                active: s.active,
                width: s.width,
                height: s.height,
                target_fps: s.target_fps,
                measured_fps: s.measured_fps,
                latency_ms: s.latency_ms,
                seq: s.seq,
            })
            .collect()
    }

    pub async fn get_latest_stream_frame(
        &self,
        stream_id: &str,
    ) -> Option<(u64, u16, u16, u64, f64, Vec<u8>)> {
        self.active_streams.read().await.get(stream_id).map(|s| {
            (
                s.seq,
                s.width,
                s.height,
                s.latency_ms,
                s.measured_fps,
                s.latest_jpeg.clone(),
            )
        })
    }

    pub async fn request_remote_input(
        &self,
        device_id: &str,
        reason: &str,
        ttl_secs: u64,
    ) -> Result<String, CoreError> {
        if !self.plugins.is_enabled("remote_input").await {
            return Err(CoreError::PermissionDenied("remote_input plugin is disabled".into()));
        }
        let bounded_ttl = ttl_secs.clamp(10, 1800);
        let session_id = Uuid::new_v4().to_string();
        let req = RemoteInputRequestPayload {
            session_id: session_id.clone(),
            ttl_secs: bounded_ttl,
            reason: reason.trim().to_owned(),
        };
        let pkt = Packet::new_sync(
            PacketType::RemoteInputRequest,
            self.identity.device_id(),
            device_id,
            &req,
        )?;
        self.send_to_session(device_id, pkt).await?;
        self.remote_input_sessions.write().await.insert(
            device_id.to_owned(),
            RemoteInputSession {
                session_id: session_id.clone(),
                device_id: device_id.to_owned(),
                active: false,
                expires_at_unix: Utc::now().timestamp() + bounded_ttl as i64,
                reason: "awaiting Android consent".into(),
            },
        );
        Ok(session_id)
    }

    pub async fn send_remote_input(
        &self,
        device_id: &str,
        session_id: &str,
        event: RemoteInputEventPayload,
    ) -> Result<(), CoreError> {
        if !self.plugins.is_enabled("remote_input").await {
            return Err(CoreError::PermissionDenied("remote_input plugin is disabled".into()));
        }
        event.validate()?;
        let now = Utc::now().timestamp();
        let sess = self
            .remote_input_sessions
            .read()
            .await
            .get(device_id)
            .cloned()
            .ok_or_else(|| CoreError::PermissionDenied("no authorized remote input session".into()))?;
        if !sess.active || sess.session_id != session_id || sess.expires_at_unix < now {
            return Err(CoreError::PermissionDenied(
                "remote input session is inactive, mismatched, or expired".into(),
            ));
        }
        let pkt = Packet::new_sync(
            PacketType::RemoteInputEvent,
            self.identity.device_id(),
            device_id,
            &event,
        )?;
        self.send_to_session(device_id, pkt).await
    }

    pub async fn stop_remote_input(
        &self,
        device_id: &str,
        session_id: &str,
        reason: &str,
    ) -> Result<(), CoreError> {
        self.remote_input_sessions.write().await.remove(device_id);
        let stop = RemoteInputStopPayload {
            session_id: session_id.to_owned(),
            reason: reason.to_owned(),
        };
        if let Ok(pkt) = Packet::new_sync(
            PacketType::RemoteInputStop,
            self.identity.device_id(),
            device_id,
            &stop,
        ) {
            let _ = self.send_to_session(device_id, pkt).await;
        }
        let _ = self.events_tx.send(CoreEvent::RemoteInputSessionUpdated {
            session_id: session_id.to_owned(),
            device_id: device_id.to_owned(),
            active: false,
            expires_at_unix: 0,
            reason: reason.to_owned(),
        });
        Ok(())
    }

    pub async fn get_remote_input_session(&self, device_id: &str) -> RemoteInputSession {
        let now = Utc::now().timestamp();
        let mut sess = self
            .remote_input_sessions
            .read()
            .await
            .get(device_id)
            .cloned()
            .unwrap_or_else(|| RemoteInputSession {
                session_id: String::new(),
                device_id: device_id.to_owned(),
                active: false,
                expires_at_unix: 0,
                reason: "none".into(),
            });
        if sess.active && sess.expires_at_unix < now {
            sess.active = false;
            sess.reason = "expired".into();
        }
        sess
    }

    pub async fn connect_device_by_id(self: &Arc<Self>, device_id: &str) -> Result<(), CoreError> {
        if self.sessions.read().await.contains_key(device_id) {
            return Ok(());
        }
        let dev = self
            .registry
            .get(device_id)
            .await
            .ok_or_else(|| CoreError::DeviceNotFound(device_id.to_owned()))?;
        if dev.revoked || !dev.paired {
            return Err(CoreError::PermissionDenied(
                "only paired non-revoked devices can connect".into(),
            ));
        }
        let addr = dev
            .addresses
            .first()
            .copied()
            .ok_or_else(|| CoreError::ConnectionRejected("device has no known network address yet; run discovery".into()))?;
        self.connect_device(device_id, addr).await
    }

    pub async fn disconnect_device(&self, device_id: &str, reason: &str) -> Result<(), CoreError> {
        let session = self.sessions.write().await.remove(device_id);
        let Some(sess) = session else {
            return Err(CoreError::DeviceNotFound(format!(
                "device {device_id} is not connected"
            )));
        };
        let _ = sess
            .tx
            .send(SessionCommand::Close(reason.to_owned()))
            .await;
        self.media_states.write().await.remove(device_id);
        self.remote_input_sessions.write().await.remove(device_id);
        let stopped_ids: Vec<(String, String)> = {
            let mut guard = self.active_streams.write().await;
            let ids: Vec<(String, String)> = guard
                .iter()
                .filter(|(_, s)| s.device_id == device_id)
                .map(|(k, v)| (k.clone(), v.kind.clone()))
                .collect();
            for (k, _) in &ids {
                guard.remove(k);
            }
            ids
        };
        for (sid, kind) in stopped_ids {
            let _ = self.events_tx.send(CoreEvent::StreamingStopped {
                stream_id: sid,
                device_id: device_id.to_owned(),
                kind,
                reason: reason.to_owned(),
            });
        }
        let _ = self.registry.set_disconnected(device_id).await;
        let _ = self.events_tx.send(CoreEvent::MediaStateUpdated {
            device_id: device_id.to_owned(),
            state: MediaMetadataPayload::default(),
        });
        Ok(())
    }

    pub async fn get_connection_status(&self) -> ConnectionStatusSummary {
        let devices = self.registry.list().await;
        let paired_devices = devices.iter().filter(|d| d.paired && !d.revoked).count();
        let connected_devices = devices
            .iter()
            .filter(|d| d.connection_state == ConnectionState::Connected)
            .count();

        ConnectionStatusSummary {
            device_id: self.identity.device_id().to_owned(),
            device_name: self.identity.device_name().to_owned(),
            cert_fingerprint: self.identity.cert_fingerprint().to_owned(),
            tcp_port: self.tcp_port,
            udp_port: self.udp_port,
            total_known_devices: devices.len(),
            paired_devices,
            connected_devices,
            enabled_plugins: self.plugins.enabled_capabilities().await,
        }
    }

    pub async fn list_plugins(&self) -> Vec<PluginStatus> {
        self.plugins.list().await
    }

    pub async fn enable_plugin(&self, plugin_name: &str) -> Result<(), CoreError> {
        self.plugins.enable(plugin_name).await?;
        let _ = self.events_tx.send(CoreEvent::PluginStateChanged {
            plugin_name: plugin_name.to_owned(),
            enabled: true,
        });
        Ok(())
    }

    pub async fn disable_plugin(&self, plugin_name: &str) -> Result<(), CoreError> {
        self.plugins.disable(plugin_name).await?;
        let _ = self.events_tx.send(CoreEvent::PluginStateChanged {
            plugin_name: plugin_name.to_owned(),
            enabled: false,
        });
        Ok(())
    }

    /// Generate a short-lived QR pairing URI (`404connect://pair?data=...`).
    pub fn create_pairing_qr(&self) -> Result<String, CoreError> {
        let (challenge, expires_at) = self
            .challenges
            .issue_challenge(PAIRING_CHALLENGE_TTL_SECS)?;
        let bind_ip = self.config.tcp_bind_addr.ip();
        let mut addrs = Vec::new();
        if bind_ip.is_unspecified() {
            for ip in active_ipv4_addrs() {
                addrs.push(format!("{ip}:{}", self.tcp_port));
            }
            addrs.push(format!("127.0.0.1:{}", self.tcp_port));
        } else {
            addrs.push(format!("{bind_ip}:{}", self.tcp_port));
        }
        let qr = PairingQrPayload {
            version: 1,
            device_id: self.identity.device_id().to_owned(),
            device_name: self.identity.device_name().to_owned(),
            cert_fingerprint: self.identity.cert_fingerprint().to_owned(),
            challenge,
            addrs,
            expires_at,
        };
        Ok(qr.to_uri()?)
    }

    /// Initiate pairing using a scanned QR URI (`404connect://pair?data=...`).
    ///
    /// Connects over mTLS with pinned server certificate fingerprint and returns the
    /// 6-digit verification code so the user can verify both devices match.
    pub async fn pair_with_qr(self: &Arc<Self>, qr_uri: &str) -> Result<String, CoreError> {
        let qr = PairingQrPayload::from_uri(qr_uri)?;
        if qr.device_id == self.identity.device_id() {
            return Err(CoreError::PairingFailed("cannot pair with self".into()));
        }

        let candidate_addrs: Vec<SocketAddr> = qr
            .addrs
            .iter()
            .filter_map(|s| s.parse::<SocketAddr>().ok())
            .collect();
        if candidate_addrs.is_empty() {
            return Err(CoreError::PairingFailed(
                "QR payload contains no valid address".into(),
            ));
        }

        // Try each advertised address in order, pinning the QR cert fingerprint.
        let mut last_err = None;
        for addr in candidate_addrs {
            match self
                .ensure_outbound_connection(&qr.device_id, addr, Some(qr.cert_fingerprint.clone()))
                .await
            {
                Ok(()) => {
                    last_err = None;
                    break;
                }
                Err(e) => {
                    last_err = Some(e);
                }
            }
        }
        if let Some(err) = last_err {
            return Err(err);
        }

        self.send_pair_request(&qr.device_id, qr.challenge, qr.expires_at)
            .await
    }

    /// Pair or approve pairing for a device:
    /// - If there is a pending incoming pairing request from `device_id`, `verification_code`
    ///   MUST match the pending request's code, after which trust is persisted and `device.pair.accept` is sent.
    /// - Otherwise, if `verification_code` is empty, initiates an outgoing pairing request and
    ///   returns the generated 6-digit verification code.
    pub async fn pair_device(
        self: &Arc<Self>,
        device_id: &str,
        verification_code: &str,
    ) -> Result<String, CoreError> {
        if device_id == self.identity.device_id() {
            return Err(CoreError::PairingFailed("cannot pair with self".into()));
        }

        if let Some(pending) = self.challenges.get_pending(device_id) {
            if pending.is_outgoing {
                return Err(CoreError::PairingFailed(
                    "waiting for remote device to approve outgoing pairing request".into(),
                ));
            }
            if verification_code.trim() != pending.verification_code {
                return Err(CoreError::PairingFailed(
                    "verification code mismatch".into(),
                ));
            }
            let pending = self
                .challenges
                .take_pending(device_id)
                .ok_or_else(|| CoreError::PairingFailed("pending pairing expired".into()))?;
            self.approve_incoming_pairing(pending).await?;
            return Ok(verification_code.trim().to_owned());
        }

        if !verification_code.trim().is_empty() {
            return Err(CoreError::PairingFailed(
                "no incoming pairing request found for device; pass empty verification_code to initiate pairing".into(),
            ));
        }

        let dev = self
            .registry
            .get(device_id)
            .await
            .ok_or_else(|| CoreError::DeviceNotFound(device_id.to_owned()))?;
        let addr = dev
            .addresses
            .first()
            .copied()
            .ok_or_else(|| CoreError::PairingFailed("device has no reachable address".into()))?;

        self.ensure_outbound_connection(device_id, addr, dev.cert_fingerprint)
            .await?;

        let challenge = generate_challenge()?;
        let expires_at = Utc::now().timestamp() + PAIRING_CHALLENGE_TTL_SECS;
        self.send_pair_request(device_id, challenge, expires_at).await
    }

    /// Explicitly reject a pending incoming pairing request.
    pub async fn reject_pairing(&self, device_id: &str, reason: &str) -> Result<(), CoreError> {
        self.challenges.take_pending(device_id);
        let pkt = Packet::new(
            PacketType::DevicePairReject,
            &PairRejectPayload {
                device_id: self.identity.device_id().to_owned(),
                reason: reason.to_owned(),
            },
        )?;
        self.send_to_session(device_id, pkt).await?;
        let _ = self.registry.set_disconnected(device_id).await;
        Ok(())
    }

    /// Revoke pairing trust for `device_id`, persist revocation, and tear down any active session.
    pub async fn unpair_device(&self, device_id: &str) -> Result<(), CoreError> {
        let existed_in_db = self.trust_store.revoke(device_id)?;
        let existed_in_reg = if existed_in_db {
            self.registry.set_revoked(device_id).await.is_some()
        } else {
            // Device was only discovered (never paired): disconnect without falsely locking it as revoked.
            self.registry.set_disconnected(device_id).await.is_some()
        };
        if !existed_in_db && !existed_in_reg {
            return Err(CoreError::DeviceNotFound(device_id.to_owned()));
        }

        let session = self.sessions.write().await.remove(device_id);
        if let Some(sess) = session {
            let _ = sess
                .tx
                .send(SessionCommand::Close("device unpaired and revoked".into()))
                .await;
        }

        let _ = self.events_tx.send(CoreEvent::DeviceUnpaired {
            device_id: device_id.to_owned(),
        });
        let _ = self.events_tx.send(CoreEvent::DeviceDisconnected {
            device_id: device_id.to_owned(),
            reason: "unpaired".into(),
        });
        Ok(())
    }

    /// Connect explicitly to a known paired device (e.g., for testing or manual reconnect).
    pub async fn connect_device(
        self: &Arc<Self>,
        device_id: &str,
        addr: SocketAddr,
    ) -> Result<(), CoreError> {
        let expected_fp = self
            .trust_store
            .get_record(device_id)?
            .filter(|r| !r.revoked)
            .map(|r| r.cert_fingerprint);
        self.ensure_outbound_connection(device_id, addr, expected_fp)
            .await
    }

    /// Gracefully shut down the daemon, closing active mTLS sessions and discovery.
    pub async fn shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
        let sessions: Vec<ActiveSession> = {
            let mut guard = self.sessions.write().await;
            guard.drain().map(|(_, s)| s).collect()
        };
        for sess in sessions {
            let _ = sess
                .tx
                .send(SessionCommand::Close("daemon shutting down".into()))
                .await;
        }
        info!("404 Connect core engine shutdown complete");
    }

    async fn handle_discovered_peer(self: &Arc<Self>, peer: DiscoveredPeer) {
        let id = peer.identity;
        let (record, newly_discovered) = self
            .registry
            .upsert_discovered(
                id.device_id.clone(),
                id.device_name.clone(),
                id.device_type,
                id.cert_fingerprint.clone(),
                id.capabilities.clone(),
                peer.addr,
            )
            .await;

        if newly_discovered {
            let _ = self.events_tx.send(CoreEvent::DeviceDiscovered {
                device: record.clone(),
            });
        }

        // Only auto-connect if already paired & NOT revoked & not already connected.
        if let Ok(TrustStatus::Trusted) = self
            .trust_store
            .check_trust(&id.device_id, &id.cert_fingerprint)
        {
            let already_connected = self.sessions.read().await.contains_key(&id.device_id);
            if !already_connected && self.identity.device_id() < id.device_id.as_str() {
                let _ = self
                    .ensure_outbound_connection(
                        &id.device_id,
                        peer.addr,
                        Some(id.cert_fingerprint),
                    )
                    .await;
            }
        }
    }

    async fn ensure_outbound_connection(
        self: &Arc<Self>,
        expected_device_id: &str,
        addr: SocketAddr,
        expected_fingerprint: Option<String>,
    ) -> Result<(), CoreError> {
        if self.sessions.read().await.contains_key(expected_device_id) {
            return Ok(());
        }

        let timeout_dur = Duration::from_secs(self.config.connection_timeout_secs.max(2));
        let tcp_stream = time::timeout(timeout_dur, TcpStream::connect(addr))
            .await
            .map_err(|_| CoreError::Timeout(format!("TCP connect to {addr} timed out")))??;
        let _ = tcp_stream.set_nodelay(true);

        let client_cfg = build_client_config(&self.identity, expected_fingerprint)?;
        let connector = TlsConnector::from(client_cfg);
        let server_name = ServerName::try_from("404connect.local".to_owned())
            .map_err(|e| CoreError::ConnectionRejected(format!("invalid SNI: {e}")))?;

        let tls_stream = time::timeout(timeout_dur, connector.connect(server_name, tcp_stream))
            .await
            .map_err(|_| CoreError::Timeout(format!("TLS handshake with {addr} timed out")))?
            .map_err(|e| CoreError::ConnectionRejected(format!("TLS handshake failed: {e}")))?;

        let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
        let eng = Arc::clone(self);
        tokio::spawn(async move {
            if let Err(e) = eng
                .run_tls_session(TlsStream::Client(tls_stream), Some(addr), None, Some(ready_tx))
                .await
            {
                debug!(%addr, "outbound mTLS session ended: {e}");
            }
        });

        let connected_id = time::timeout(timeout_dur, ready_rx)
            .await
            .map_err(|_| CoreError::Timeout("identity exchange timed out".into()))?
            .map_err(|_| CoreError::ConnectionRejected("session closed during handshake".into()))??;

        if connected_id != expected_device_id {
            return Err(CoreError::ConnectionRejected(format!(
                "remote reported device_id {connected_id}, expected {expected_device_id}"
            )));
        }

        Ok(())
    }

    async fn handle_inbound_tcp(
        self: &Arc<Self>,
        tcp_stream: TcpStream,
        remote_addr: SocketAddr,
        acceptor: TlsAcceptor,
    ) -> Result<(), CoreError> {
        let timeout_dur = Duration::from_secs(self.config.connection_timeout_secs.max(2));
        let mut tls_stream = time::timeout(timeout_dur, acceptor.accept(tcp_stream))
            .await
            .map_err(|_| CoreError::Timeout("inbound TLS handshake timed out".into()))?
            .map_err(|e| CoreError::ConnectionRejected(format!("inbound TLS failed: {e}")))?;

        let mut first4 = [0u8; 4];
        time::timeout(timeout_dur, tls_stream.read_exact(&mut first4))
            .await
            .map_err(|_| CoreError::Timeout("timed out reading stream preamble".into()))??;

        if first4 == BINARY_STREAM_MAGIC {
            return self
                .handle_inbound_binary_stream(tls_stream, remote_addr, first4)
                .await;
        }
        if first4 == MEDIA_STREAM_MAGIC {
            return self
                .handle_inbound_media_stream(tls_stream, remote_addr, first4)
                .await;
        }

        self.run_tls_session(
            TlsStream::Server(tls_stream),
            Some(remote_addr),
            Some(first4),
            None,
        )
        .await
    }

    async fn run_tls_session(
        self: &Arc<Self>,
        mut tls_stream: TlsStream<TcpStream>,
        remote_addr: Option<SocketAddr>,
        initial_prefix: Option<[u8; 4]>,
        ready_tx: Option<tokio::sync::oneshot::Sender<Result<String, CoreError>>>,
    ) -> Result<(), CoreError> {
        let peer_cert_der = tls_stream
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|certs| certs.first())
            .map(|c| c.as_ref().to_vec())
            .ok_or_else(|| CoreError::ConnectionRejected("peer presented no TLS certificate".into()))?;
        let peer_fp = sha256_hex(&peer_cert_der);

        // Step 1: Client-first DeviceIdentity exchange over encrypted TLS channel.
        // The server reads the client's identity and checks revocation/trust BEFORE
        // replying with its own identity, so revoked peers receive an immediate
        // deterministic rejection during `connect_device`.
        let local_id_pkt = Packet::new(
            PacketType::DeviceIdentity,
            &IdentityPayload {
                device_id: self.identity.device_id().to_owned(),
                device_name: self.identity.device_name().to_owned(),
                device_type: self.identity.device_type(),
                protocol_version: PROTOCOL_VERSION,
                tcp_port: self.tcp_port,
                cert_fingerprint: self.identity.cert_fingerprint().to_owned(),
                capabilities: self.plugins.enabled_capabilities().await,
            },
        )?;

        let is_server = matches!(tls_stream, TlsStream::Server(_));
        let timeout_dur = Duration::from_secs(self.config.connection_timeout_secs.max(2));

        let peer_id_pkt = if is_server {
            match initial_prefix {
                Some(prefix) => time::timeout(
                    timeout_dur,
                    read_packet_with_len_prefix(&mut tls_stream, prefix),
                )
                .await
                .map_err(|_| CoreError::Timeout("timed out waiting for peer identity".into()))??,
                None => time::timeout(timeout_dur, read_packet(&mut tls_stream))
                    .await
                    .map_err(|_| CoreError::Timeout("timed out waiting for peer identity".into()))??,
            }
        } else {
            write_packet(&mut tls_stream, &local_id_pkt).await?;
            time::timeout(timeout_dur, read_packet(&mut tls_stream))
                .await
                .map_err(|_| CoreError::Timeout("timed out waiting for peer identity".into()))??
        };

        if peer_id_pkt.packet_type == PacketType::DeviceDisconnect {
            let disc: DisconnectPayload = peer_id_pkt.parse_payload()?;
            let err_msg = disc.reason.clone();
            if let Some(tx) = ready_tx {
                let _ = tx.send(Err(CoreError::ConnectionRejected(err_msg.clone())));
            }
            return Err(CoreError::ConnectionRejected(err_msg));
        }

        if peer_id_pkt.packet_type != PacketType::DeviceIdentity {
            let err = CoreError::ConnectionRejected("expected device.identity packet".into());
            if let Some(tx) = ready_tx {
                let _ = tx.send(Err(CoreError::ConnectionRejected("expected device.identity".into())));
            }
            return Err(err);
        }

        let peer_identity: IdentityPayload = peer_id_pkt.parse_payload()?;
        peer_identity.validate()?;

        if peer_identity.cert_fingerprint != peer_fp {
            let err = CoreError::ConnectionRejected(
                "identity cert_fingerprint does not match TLS peer certificate".into(),
            );
            if let Some(tx) = ready_tx {
                let _ = tx.send(Err(CoreError::ConnectionRejected("fingerprint mismatch".into())));
            }
            return Err(err);
        }

        if peer_identity.device_id == self.identity.device_id() {
            if let Some(tx) = ready_tx {
                let _ = tx.send(Err(CoreError::ConnectionRejected("self-connection rejected".into())));
            }
            return Err(CoreError::ConnectionRejected("self-connection rejected".into()));
        }

        let peer_id = peer_identity.device_id.clone();
        let trust_status = self.trust_store.check_trust(&peer_id, &peer_fp)?;

        let mut is_trusted = match trust_status {
            TrustStatus::Trusted => {
                self.trust_store.touch_last_seen(&peer_id)?;
                true
            }
            TrustStatus::FingerprintMismatch => {
                let _ = write_packet(
                    &mut tls_stream,
                    &Packet::new(
                        PacketType::DeviceDisconnect,
                        &DisconnectPayload {
                            reason: "certificate fingerprint mismatch".into(),
                        },
                    )?,
                )
                .await;
                let _ = time::timeout(Duration::from_millis(400), tls_stream.shutdown()).await;
                if let Some(tx) = ready_tx {
                    let _ = tx.send(Err(CoreError::ConnectionRejected(
                        "certificate fingerprint mismatch".into(),
                    )));
                }
                return Err(CoreError::ConnectionRejected(
                    "certificate fingerprint mismatch".into(),
                ));
            }
            TrustStatus::Revoked => {
                // Revoked devices cannot reconnect as trusted devices.
                if is_server {
                    let _ = write_packet(
                        &mut tls_stream,
                        &Packet::new(
                            PacketType::DeviceDisconnect,
                            &DisconnectPayload {
                                reason: "device trust has been revoked".into(),
                            },
                        )?,
                    )
                    .await;
                    let _ = time::timeout(Duration::from_millis(400), tls_stream.shutdown()).await;
                    return Err(CoreError::ConnectionRejected(
                        "revoked device cannot reconnect".into(),
                    ));
                }
                false
            }
            TrustStatus::Unknown => false,
        };

        if is_server {
            write_packet(&mut tls_stream, &local_id_pkt).await?;
        }

        let resolved_peer_addr = remote_addr.map(|a| SocketAddr::new(a.ip(), peer_identity.tcp_port));
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<SessionCommand>(64);
        {
            let mut guard = self.sessions.write().await;
            if let Some(old) = guard.insert(
                peer_id.clone(),
                ActiveSession {
                    tx: cmd_tx.clone(),
                    peer_fingerprint: peer_fp.clone(),
                    peer_name: peer_identity.device_name.clone(),
                    peer_type: peer_identity.device_type,
                    peer_capabilities: peer_identity.capabilities.clone(),
                    peer_addr: resolved_peer_addr,
                    trusted: is_trusted,
                },
            ) {
                let _ = old
                    .tx
                    .send(SessionCommand::Close("superseded by newer session".into()))
                    .await;
            }
        }

        if is_trusted {
            self.registry
                .set_connected(
                    &peer_id,
                    peer_identity.device_name.clone(),
                    peer_identity.device_type,
                    peer_fp.clone(),
                    peer_identity.capabilities.clone(),
                    true,
                    resolved_peer_addr,
                )
                .await;
            let _ = self.events_tx.send(CoreEvent::DeviceConnected {
                device_id: peer_id.clone(),
                device_name: peer_identity.device_name.clone(),
            });
            let eng_sync = Arc::clone(self);
            let pid_sync = peer_id.clone();
            tokio::spawn(async move {
                eng_sync.on_peer_connected_sync(&pid_sync).await;
            });
        } else if let Some(addr) = remote_addr {
            self.registry
                .upsert_discovered(
                    peer_id.clone(),
                    peer_identity.device_name.clone(),
                    peer_identity.device_type,
                    peer_fp.clone(),
                    peer_identity.capabilities.clone(),
                    SocketAddr::new(addr.ip(), peer_identity.tcp_port),
                )
                .await;
        }

        if let Some(tx) = ready_tx {
            let _ = tx.send(Ok(peer_id.clone()));
        }

        let (mut rd, mut wr) = tokio::io::split(tls_stream);
        let (outbound_tx, mut outbound_rx) = mpsc::channel::<Packet>(64);
        let (inbound_tx, mut inbound_rx) = mpsc::channel::<Result<Packet, CoreError>>(64);
        let mut heartbeat_ticker =
            time::interval(Duration::from_secs(self.config.heartbeat_interval_secs.max(2)));
        let mut hb_seq: u64 = 0;
        let mut sd = self.shutdown_tx.subscribe();
        let mut disconnect_reason = "connection closed".to_owned();

        // Writer task.
        let writer_handle = tokio::spawn(async move {
            while let Some(pkt) = outbound_rx.recv().await {
                if write_packet(&mut wr, &pkt).await.is_err() {
                    break;
                }
            }
            let _ = time::timeout(Duration::from_millis(300), wr.shutdown()).await;
        });

        // Dedicated reader task (keeps packet framing cancel-safe across tokio::select!).
        let reader_handle = tokio::spawn(async move {
            loop {
                let res = read_packet(&mut rd).await;
                let is_err = res.is_err();
                if inbound_tx.send(res).await.is_err() || is_err {
                    break;
                }
            }
        });

        loop {
            tokio::select! {
                changed = sd.changed() => {
                    if changed.is_err() || *sd.borrow() {
                        disconnect_reason = "daemon shutdown".into();
                        break;
                    }
                }
                _ = heartbeat_ticker.tick(), if is_trusted => {
                    hb_seq += 1;
                    if let Ok(pkt) = Packet::new(PacketType::DeviceHeartbeat, &HeartbeatPayload { sequence: hb_seq }) {
                        if outbound_tx.send(pkt).await.is_err() {
                            break;
                        }
                    }
                }
                maybe_cmd = cmd_rx.recv() => {
                    match maybe_cmd {
                        Some(SessionCommand::Send(pkt)) => {
                            // Refresh trust flag if pairing just completed.
                            if let Some(sess) = self.sessions.read().await.get(&peer_id) {
                                is_trusted = sess.trusted;
                            }
                            if outbound_tx.send(pkt).await.is_err() {
                                break;
                            }
                        }
                        Some(SessionCommand::Close(reason)) => {
                            disconnect_reason = reason.clone();
                            if let Ok(pkt) = Packet::new(PacketType::DeviceDisconnect, &DisconnectPayload { reason }) {
                                let _ = outbound_tx.send(pkt).await;
                            }
                            break;
                        }
                        None => break,
                    }
                }
                maybe_pkt = inbound_rx.recv() => {
                    let Some(pkt_res) = maybe_pkt else {
                        break;
                    };
                    match pkt_res {
                        Ok(pkt) => {
                            // Re-check live trust state in case user just approved pairing.
                            if let Some(sess) = self.sessions.read().await.get(&peer_id) {
                                is_trusted = sess.trusted;
                            }

                            if !is_trusted && !pkt.packet_type.allowed_unpaired() {
                                disconnect_reason = format!(
                                    "unauthorized packet '{}' on unpaired session",
                                    pkt.packet_type.as_str()
                                );
                                warn!(%peer_id, %disconnect_reason);
                                break;
                            }

                            match self.handle_session_packet(&peer_id, &peer_cert_der, &peer_fp, &pkt).await {
                                Ok(Some(SessionTransition::PromotedToTrusted)) => {
                                    is_trusted = true;
                                }
                                Ok(Some(SessionTransition::Disconnect(reason))) => {
                                    disconnect_reason = reason;
                                    break;
                                }
                                Ok(None) => {}
                                Err(e) => {
                                    warn!(%peer_id, "packet handling error: {e}");
                                    disconnect_reason = e.to_string();
                                    break;
                                }
                            }
                        }
                        Err(e) => {
                            debug!(%peer_id, "read_packet ended: {e}");
                            break;
                        }
                    }
                }
            }
        }

        drop(outbound_tx);
        reader_handle.abort();
        let _ = time::timeout(Duration::from_millis(500), writer_handle).await;

        self.sessions.write().await.remove(&peer_id);
        self.media_states.write().await.remove(&peer_id);
        let _ = self.registry.set_disconnected(&peer_id).await;
        if is_trusted {
            let _ = self.events_tx.send(CoreEvent::MediaStateUpdated {
                device_id: peer_id.clone(),
                state: MediaMetadataPayload::default(),
            });
            let _ = self.events_tx.send(CoreEvent::DeviceDisconnected {
                device_id: peer_id,
                reason: disconnect_reason,
            });
        }
        Ok(())
    }

    async fn send_pair_request(
        &self,
        peer_id: &str,
        challenge: String,
        expires_at: i64,
    ) -> Result<String, CoreError> {
        let sess = self
            .sessions
            .read()
            .await
            .get(peer_id)
            .cloned()
            .ok_or_else(|| CoreError::PairingFailed("no active TLS session to peer".into()))?;

        let verification_code = compute_verification_code(
            self.identity.cert_fingerprint(),
            &sess.peer_fingerprint,
            &challenge,
        );
        let transcript = pairing_transcript(
            self.identity.device_id(),
            self.identity.cert_fingerprint(),
            peer_id,
            &sess.peer_fingerprint,
            &challenge,
        );
        let sig = self.identity.sign(&transcript)?;

        self.challenges.insert_pending(PendingPairing {
            peer_device_id: peer_id.to_owned(),
            peer_device_name: sess.peer_name.clone(),
            peer_fingerprint: sess.peer_fingerprint.clone(),
            challenge: challenge.clone(),
            verification_code: verification_code.clone(),
            expires_at,
            is_outgoing: true,
        });
        self.registry.set_pairing_pending(peer_id).await;

        let req_pkt = Packet::new(
            PacketType::DevicePairRequest,
            &PairRequestPayload {
                device_id: self.identity.device_id().to_owned(),
                device_name: self.identity.device_name().to_owned(),
                cert_fingerprint: self.identity.cert_fingerprint().to_owned(),
                challenge,
                verification_code: verification_code.clone(),
                signature: B64.encode(sig),
                expires_at,
            },
        )?;
        self.send_to_session(peer_id, req_pkt).await?;
        Ok(verification_code)
    }

    async fn approve_incoming_pairing(
        self: &Arc<Self>,
        pending: PendingPairing,
    ) -> Result<(), CoreError> {
        let sess = self
            .sessions
            .read()
            .await
            .get(&pending.peer_device_id)
            .cloned()
            .ok_or_else(|| CoreError::PairingFailed("peer disconnected before approval".into()))?;

        if sess.peer_fingerprint != pending.peer_fingerprint {
            return Err(CoreError::PairingFailed(
                "peer TLS certificate changed during pairing".into(),
            ));
        }

        let transcript = pairing_transcript(
            &pending.peer_device_id,
            &pending.peer_fingerprint,
            self.identity.device_id(),
            self.identity.cert_fingerprint(),
            &pending.challenge,
        );
        let sig = self.identity.sign(&transcript)?;

        self.trust_store.record_paired(
            &pending.peer_device_id,
            &pending.peer_device_name,
            sess.peer_type,
            &pending.peer_fingerprint,
            &sess.peer_capabilities,
        )?;

        if let Some(s) = self.sessions.write().await.get_mut(&pending.peer_device_id) {
            s.trusted = true;
        }

        self.registry
            .set_connected(
                &pending.peer_device_id,
                pending.peer_device_name.clone(),
                sess.peer_type,
                pending.peer_fingerprint.clone(),
                sess.peer_capabilities.clone(),
                true,
                None,
            )
            .await;

        let accept_pkt = Packet::new(
            PacketType::DevicePairAccept,
            &PairAcceptPayload {
                device_id: self.identity.device_id().to_owned(),
                cert_fingerprint: self.identity.cert_fingerprint().to_owned(),
                challenge: pending.challenge,
                verification_code: pending.verification_code,
                signature: B64.encode(sig),
            },
        )?;
        self.send_to_session(&pending.peer_device_id, accept_pkt)
            .await?;

        let _ = self.events_tx.send(CoreEvent::DevicePaired {
            device_id: pending.peer_device_id.clone(),
            device_name: pending.peer_device_name.clone(),
        });
        let _ = self.events_tx.send(CoreEvent::DeviceConnected {
            device_id: pending.peer_device_id.clone(),
            device_name: pending.peer_device_name,
        });
        let eng_sync = Arc::clone(self);
        let pid_sync = pending.peer_device_id;
        tokio::spawn(async move {
            eng_sync.on_peer_connected_sync(&pid_sync).await;
        });

        Ok(())
    }

    async fn handle_session_packet(
        self: &Arc<Self>,
        peer_id: &str,
        peer_cert_der: &[u8],
        peer_fp: &str,
        pkt: &Packet,
    ) -> Result<Option<SessionTransition>, CoreError> {
        match pkt.packet_type {
            PacketType::DeviceHeartbeat => {
                self.registry.touch(peer_id).await;
                let _ = self.trust_store.touch_last_seen(peer_id);
                Ok(None)
            }
            PacketType::DeviceDisconnect => {
                let payload: DisconnectPayload = pkt.parse_payload()?;
                Ok(Some(SessionTransition::Disconnect(payload.reason)))
            }
            PacketType::DevicePairRequest => {
                let req: PairRequestPayload = pkt.parse_payload()?;
                req.validate()?;
                if req.device_id != peer_id || req.cert_fingerprint != peer_fp {
                    return Err(CoreError::PairingFailed(
                        "pair request identity does not match TLS session".into(),
                    ));
                }
                if Utc::now().timestamp() > req.expires_at {
                    return Err(CoreError::PairingFailed("pairing challenge expired".into()));
                }

                // If the challenge matches one we issued via QR, consume it (single-use);
                // otherwise verify it is a valid interactive pairing request.
                let _ = self.challenges.consume_issued_challenge(&req.challenge);

                let expected_sas = compute_verification_code(
                    peer_fp,
                    self.identity.cert_fingerprint(),
                    &req.challenge,
                );
                if req.verification_code != expected_sas {
                    return Err(CoreError::PairingFailed(
                        "verification code does not match fingerprints and challenge".into(),
                    ));
                }

                let sig_bytes = B64
                    .decode(req.signature.as_bytes())
                    .map_err(|_| CoreError::PairingFailed("invalid signature base64".into()))?;
                let transcript = pairing_transcript(
                    peer_id,
                    peer_fp,
                    self.identity.device_id(),
                    self.identity.cert_fingerprint(),
                    &req.challenge,
                );
                verify_cert_signature(peer_cert_der, &transcript, &sig_bytes)?;

                self.challenges.insert_pending(PendingPairing {
                    peer_device_id: peer_id.to_owned(),
                    peer_device_name: req.device_name.clone(),
                    peer_fingerprint: peer_fp.to_owned(),
                    challenge: req.challenge,
                    verification_code: expected_sas.clone(),
                    expires_at: req.expires_at,
                    is_outgoing: false,
                });
                self.registry.set_pairing_pending(peer_id).await;

                let _ = self.events_tx.send(CoreEvent::PairingRequested {
                    device_id: peer_id.to_owned(),
                    device_name: req.device_name,
                    verification_code: expected_sas,
                    expires_at: req.expires_at,
                });
                Ok(None)
            }
            PacketType::DevicePairAccept => {
                let acc: PairAcceptPayload = pkt.parse_payload()?;
                acc.validate()?;
                if acc.device_id != peer_id || acc.cert_fingerprint != peer_fp {
                    return Err(CoreError::PairingFailed(
                        "pair accept identity does not match TLS session".into(),
                    ));
                }

                let pending = self
                    .challenges
                    .take_pending(peer_id)
                    .ok_or_else(|| CoreError::PairingFailed("unexpected pair accept".into()))?;
                if !pending.is_outgoing
                    || pending.challenge != acc.challenge
                    || pending.verification_code != acc.verification_code
                {
                    return Err(CoreError::PairingFailed(
                        "pair accept challenge or verification code mismatch".into(),
                    ));
                }

                let sig_bytes = B64
                    .decode(acc.signature.as_bytes())
                    .map_err(|_| CoreError::PairingFailed("invalid accept signature base64".into()))?;
                let transcript = pairing_transcript(
                    self.identity.device_id(),
                    self.identity.cert_fingerprint(),
                    peer_id,
                    peer_fp,
                    &acc.challenge,
                );
                verify_cert_signature(peer_cert_der, &transcript, &sig_bytes)?;

                let sess = self
                    .sessions
                    .read()
                    .await
                    .get(peer_id)
                    .cloned()
                    .ok_or_else(|| CoreError::PairingFailed("session missing".into()))?;

                self.trust_store.record_paired(
                    peer_id,
                    &sess.peer_name,
                    sess.peer_type,
                    peer_fp,
                    &sess.peer_capabilities,
                )?;
                if let Some(s) = self.sessions.write().await.get_mut(peer_id) {
                    s.trusted = true;
                }

                self.registry
                    .set_connected(
                        peer_id,
                        sess.peer_name.clone(),
                        sess.peer_type,
                        peer_fp.to_owned(),
                        sess.peer_capabilities.clone(),
                        true,
                        None,
                    )
                    .await;

                let _ = self.events_tx.send(CoreEvent::DevicePaired {
                    device_id: peer_id.to_owned(),
                    device_name: sess.peer_name.clone(),
                });
                let _ = self.events_tx.send(CoreEvent::DeviceConnected {
                    device_id: peer_id.to_owned(),
                    device_name: sess.peer_name,
                });
                let eng_sync = Arc::clone(self);
                let pid_sync = peer_id.to_owned();
                tokio::spawn(async move {
                    eng_sync.on_peer_connected_sync(&pid_sync).await;
                });

                Ok(Some(SessionTransition::PromotedToTrusted))
            }
            PacketType::DevicePairReject => {
                let rej: PairRejectPayload = pkt.parse_payload()?;
                self.challenges.take_pending(peer_id);
                let _ = self.registry.set_disconnected(peer_id).await;
                Ok(Some(SessionTransition::Disconnect(format!(
                    "pairing rejected: {}",
                    rej.reason
                ))))
            }
            PacketType::DeviceIdentity | PacketType::DeviceDiscovered => Ok(None),
            _ if pkt.packet_type.is_sync_event() => {
                self.handle_sync_packet(peer_id, pkt).await?;
                Ok(None)
            }
            _ => {
                self.plugins.dispatch(peer_id, pkt).await?;
                Ok(None)
            }
        }
    }

    async fn on_peer_connected_sync(self: &Arc<Self>, peer_id: &str) {
        let _ = self.registry.touch(peer_id).await;

        // 1. Send local status update and request peer status.
        if self.plugins.is_enabled("battery").await {
            let status = collect_local_device_status(self.plugins.enabled_capabilities().await);
            if let Ok(pkt) = Packet::new_sync(
                PacketType::DeviceStatusUpdate,
                self.identity.device_id(),
                peer_id,
                &status,
            ) {
                let _ = self.send_to_session(peer_id, pkt).await;
            }
            let _ = self.request_device_status(peer_id).await;
        }

        // 2. Flush any deferred clipboard update queued while disconnected.
        if self.plugins.is_enabled("clipboard").await {
            if let Some(deferred) = self.clipboard.take_deferred(peer_id) {
                let _ = self
                    .broadcast_clipboard_payload(Some(peer_id), deferred)
                    .await;
            }
        }

        // 3. Request initial media session metadata if media plugin is enabled.
        if self.plugins.is_enabled("media").await {
            let _ = self.request_media_state(peer_id).await;
        }
    }

    async fn handle_sync_packet(
        self: &Arc<Self>,
        peer_id: &str,
        pkt: &Packet,
    ) -> Result<(), CoreError> {
        let event_id = pkt.effective_event_id().to_owned();
        let event_type = pkt.packet_type.as_str().to_owned();
        let now = Utc::now().timestamp();

        // 1. Validate source/destination device IDs if supplied.
        if let Some(src) = &pkt.source_device_id {
            if src != peer_id {
                self.send_sync_error(
                    peer_id,
                    &event_id,
                    &event_type,
                    "source_mismatch",
                    "source_device_id does not match authenticated peer",
                )
                .await;
                return Ok(());
            }
        }
        if let Some(dst) = &pkt.destination_device_id {
            if dst != self.identity.device_id() {
                self.send_sync_error(
                    peer_id,
                    &event_id,
                    &event_type,
                    "destination_mismatch",
                    "destination_device_id does not match local device",
                )
                .await;
                return Ok(());
            }
        }

        // 2. Never send ack-on-ack or error-on-error.
        if matches!(
            pkt.packet_type,
            PacketType::SyncEventAck | PacketType::SyncEventError
        ) {
            let _ = self.sync_store.record_sync_event(&SyncEventRecord {
                event_id,
                source_device_id: peer_id.to_owned(),
                destination_device_id: self.identity.device_id().to_owned(),
                event_type,
                timestamp_unix: pkt.timestamp,
                direction: "inbound".into(),
                status: "acked".into(),
                summary: String::new(),
                created_at: now,
            });
            return Ok(());
        }

        // 3. Duplicate-event protection (skip for high-frequency chunk/progress streams).
        let check_dedup = !matches!(
            pkt.packet_type,
            PacketType::FileTransferChunk | PacketType::FileTransferProgress
        );
        if check_dedup && self.sync_store.has_sync_event(&event_id).unwrap_or(false) {
            self.send_sync_ack(peer_id, &event_id, &event_type, "duplicate")
                .await;
            return Ok(());
        }

        // 4. Permission validation (PluginManager + per-device sync_preferences).
        let prefs = self.sync_store.get_preferences(peer_id)?;
        let required_plugin = match pkt.packet_type {
            PacketType::ClipboardUpdate
            | PacketType::ClipboardAck
            | PacketType::ClipboardSyncRequest => ("clipboard", prefs.clipboard_enabled),
            PacketType::FileTransferRequest
            | PacketType::FileTransferAccept
            | PacketType::FileTransferReject
            | PacketType::FileTransferChunk
            | PacketType::FileTransferProgress
            | PacketType::FileTransferComplete
            | PacketType::FileTransferCancel => ("file_transfer", prefs.file_transfer_enabled),
            PacketType::NotificationCreated
            | PacketType::NotificationDismiss
            | PacketType::NotificationAck => ("notifications", prefs.notifications_enabled),
            PacketType::DeviceStatus
            | PacketType::DeviceStatusUpdate
            | PacketType::DeviceStatusRequest
            | PacketType::DeviceStatusResponse => ("battery", prefs.device_status_enabled),
            PacketType::MediaMetadata
            | PacketType::MediaControl
            | PacketType::MediaRequest => ("media", true),
            _ => ("", true),
        };

        if !required_plugin.0.is_empty()
            && (!self.plugins.is_enabled(required_plugin.0).await || !required_plugin.1)
        {
            let msg = format!("permission denied for plugin '{}'", required_plugin.0);
            let _ = self.sync_store.record_sync_event(&SyncEventRecord {
                event_id: event_id.clone(),
                source_device_id: peer_id.to_owned(),
                destination_device_id: self.identity.device_id().to_owned(),
                event_type: event_type.clone(),
                timestamp_unix: pkt.timestamp,
                direction: "inbound".into(),
                status: "rejected".into(),
                summary: msg.clone(),
                created_at: now,
            });
            self.send_sync_error(peer_id, &event_id, &event_type, "permission_denied", &msg)
                .await;
            return Ok(());
        }

        self.registry.touch(peer_id).await;
        let _ = self.trust_store.touch_last_seen(peer_id);

        // 5. Route to subsystem handler.
        let mut ack_status = "applied";
        let mut summary = String::new();
        let outcome: Result<(), CoreError> = match pkt.packet_type {
            PacketType::ClipboardUpdate => {
                let p: ClipboardUpdatePayload = pkt.parse_payload()?;
                let applied = self
                    .clipboard
                    .apply_remote(&p, prefs.clipboard_max_bytes as usize)
                    .await?;
                if applied {
                    self.record_opt_in_clipboard_history("inbound", &p.text, now).await;
                }
                let _ = self.sync_store.record_clipboard_event(&ClipboardEventRecord {
                    event_id: p.event_id.clone(),
                    device_id: peer_id.to_owned(),
                    direction: "inbound".into(),
                    content_hash: p.content_hash.clone(),
                    byte_len: p.byte_len as u64,
                    source_origin: p.source_origin.clone(),
                    applied,
                    timestamp_unix: now,
                });
                if !applied {
                    ack_status = "duplicate";
                } else {
                    let _ = self.events_tx.send(CoreEvent::ClipboardUpdated {
                        device_id: peer_id.to_owned(),
                        event_id: p.event_id.clone(),
                        text: p.text.clone(),
                        content_hash: p.content_hash.clone(),
                        source_origin: p.source_origin.clone(),
                    });
                }
                summary = format!("{} bytes", p.byte_len);
                let ack = ClipboardAckPayload {
                    event_id: p.event_id,
                    content_hash: p.content_hash,
                    applied,
                    reason: None,
                };
                if let Ok(ack_pkt) = Packet::new_sync(
                    PacketType::ClipboardAck,
                    self.identity.device_id(),
                    peer_id,
                    &ack,
                ) {
                    let _ = self.send_to_session(peer_id, ack_pkt).await;
                }
                Ok(())
            }
            PacketType::ClipboardAck => {
                ack_status = "acked";
                Ok(())
            }
            PacketType::ClipboardSyncRequest => {
                if let Some(latest) = self
                    .clipboard
                    .latest_outbound_payload(prefs.clipboard_max_bytes as usize)
                {
                    let _ = self
                        .broadcast_clipboard_payload(Some(peer_id), latest)
                        .await;
                }
                Ok(())
            }
            PacketType::FileTransferRequest => {
                let req: FileTransferRequestPayload = pkt.parse_payload()?;
                if !prefs.auto_accept_files {
                    let _ = self
                        .file_transfer
                        .record_rejected(peer_id, &req, "auto-accept disabled");
                    let rej = FileTransferRejectPayload {
                        transfer_id: req.transfer_id,
                        reason: "auto-accept disabled".into(),
                    };
                    if let Ok(rp) = Packet::new_sync(
                        PacketType::FileTransferReject,
                        self.identity.device_id(),
                        peer_id,
                        &rej,
                    ) {
                        let _ = self.send_to_session(peer_id, rp).await;
                    }
                    ack_status = "rejected";
                    Ok(())
                } else {
                    let dl_dir = PathBuf::from(&prefs.download_dir);
                    match self.file_transfer.accept_inbound_request(
                        peer_id,
                        &req,
                        &dl_dir,
                        self.tcp_port,
                    ) {
                        Ok((accept, pending)) => {
                            summary = format!("{} ({} bytes)", req.file_name, req.file_size);
                            let _ = self.events_tx.send(CoreEvent::TransferStarted {
                                transfer_id: req.transfer_id.clone(),
                                device_id: peer_id.to_owned(),
                                file_name: req.file_name.clone(),
                                total_bytes: req.file_size,
                            });
                            let acc_pkt = Packet::new_sync(
                                PacketType::FileTransferAccept,
                                self.identity.device_id(),
                                peer_id,
                                &accept,
                            )?;
                            self.send_to_session(peer_id, acc_pkt).await?;

                            if req.direction_mode.as_deref() == Some("pull") {
                                self.spawn_pull_transfer(
                                    peer_id.to_owned(),
                                    req.transfer_id,
                                    req.stream_port,
                                    pending.resume_offset,
                                )
                                .await;
                            }
                            Ok(())
                        }
                        Err(e) => {
                            let reason = e.to_string();
                            let _ = self.file_transfer.record_rejected(peer_id, &req, &reason);
                            let rej = FileTransferRejectPayload {
                                transfer_id: req.transfer_id,
                                reason: reason.clone(),
                            };
                            if let Ok(rp) = Packet::new_sync(
                                PacketType::FileTransferReject,
                                self.identity.device_id(),
                                peer_id,
                                &rej,
                            ) {
                                let _ = self.send_to_session(peer_id, rp).await;
                            }
                            Err(e)
                        }
                    }
                }
            }
            PacketType::FileTransferAccept => {
                let acc: FileTransferAcceptPayload = pkt.parse_payload()?;
                // If peer specified a non-zero stream_port AND did not request pull mode, we can push;
                // in pull mode the receiver connects to our `tcp_port` directly.
                if acc.stream_port > 0 {
                    if let Some(pending) = self.file_transfer.get_outbound(&acc.transfer_id) {
                        summary = format!("accepted {} @ offset {}", pending.file_name, acc.resume_offset);
                        // Wait briefly? No: only push if the peer is listening as a push receiver;
                        // for Rust->Rust or Android->Rust where sender requested "pull", peer initiates pull.
                    }
                }
                Ok(())
            }
            PacketType::FileTransferReject => {
                let rej: FileTransferRejectPayload = pkt.parse_payload()?;
                self.file_transfer.handle_remote_reject(&rej)?;
                let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                    transfer_id: rej.transfer_id,
                    device_id: peer_id.to_owned(),
                    success: false,
                });
                Ok(())
            }
            PacketType::FileTransferChunk => Ok(()),
            PacketType::FileTransferProgress => {
                let prog: FileTransferProgressPayload = pkt.parse_payload()?;
                let state = prog
                    .state
                    .clone()
                    .unwrap_or_else(|| if prog.completed { "completed".into() } else { "active".into() });
                let _ = self.sync_store.update_transfer_progress(
                    &prog.transfer_id,
                    prog.bytes_transferred,
                    &state,
                    None,
                );
                let _ = self.events_tx.send(CoreEvent::TransferProgress {
                    transfer_id: prog.transfer_id,
                    device_id: peer_id.to_owned(),
                    bytes_transferred: prog.bytes_transferred,
                    total_bytes: prog.total_bytes,
                    state,
                });
                Ok(())
            }
            PacketType::FileTransferComplete => {
                let comp: FileTransferCompletePayload = pkt.parse_payload()?;
                let state = if comp.verified { "completed" } else { "failed" };
                let _ = self.sync_store.update_transfer_progress(
                    &comp.transfer_id,
                    comp.bytes_transferred,
                    state,
                    comp.error.as_deref(),
                );
                let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                    transfer_id: comp.transfer_id,
                    device_id: peer_id.to_owned(),
                    success: comp.verified,
                });
                Ok(())
            }
            PacketType::FileTransferCancel => {
                let cancel: FileTransferCancelPayload = pkt.parse_payload()?;
                self.file_transfer.handle_cancel(&cancel)?;
                if cancel.pause_only {
                    let bytes = self
                        .sync_store
                        .get_transfer(&cancel.transfer_id)?
                        .map(|r| (r.bytes_transferred, r.file_size))
                        .unwrap_or((0, 0));
                    let _ = self.events_tx.send(CoreEvent::TransferProgress {
                        transfer_id: cancel.transfer_id,
                        device_id: peer_id.to_owned(),
                        bytes_transferred: bytes.0,
                        total_bytes: bytes.1,
                        state: "paused".into(),
                    });
                } else {
                    let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                        transfer_id: cancel.transfer_id,
                        device_id: peer_id.to_owned(),
                        success: false,
                    });
                }
                Ok(())
            }
            PacketType::NotificationCreated => {
                let n: NotificationCreatedPayload = pkt.parse_payload()?;
                let (rec, accepted) = self
                    .notifications
                    .handle_created(peer_id, &n, &prefs)
                    .await?;
                summary = format!("{} ({})", rec.app_name, rec.package_name);
                if accepted {
                    let _ = self.events_tx.send(CoreEvent::NotificationReceived {
                        device_id: peer_id.to_owned(),
                        notification_id: rec.notification_id.clone(),
                        app_name: rec.app_name,
                        package_name: rec.package_name,
                        title: rec.title,
                        body: rec.body_preview,
                        posted_at: rec.posted_at,
                        privacy_redacted: rec.privacy_redacted,
                    });
                } else {
                    ack_status = "duplicate";
                }
                let ack = NotificationAckPayload {
                    notification_id: n.notification_id,
                    desktop_notification_id: rec.desktop_id,
                    accepted,
                    reason: None,
                };
                if let Ok(ap) = Packet::new_sync(
                    PacketType::NotificationAck,
                    self.identity.device_id(),
                    peer_id,
                    &ack,
                ) {
                    let _ = self.send_to_session(peer_id, ap).await;
                }
                Ok(())
            }
            PacketType::NotificationDismiss => {
                let d: NotificationDismissPayload = pkt.parse_payload()?;
                let _ = self
                    .notifications
                    .handle_remote_dismiss(peer_id, &d)
                    .await?;
                let _ = self.events_tx.send(CoreEvent::NotificationDismissed {
                    device_id: peer_id.to_owned(),
                    notification_id: d.notification_id,
                    reason: d.reason,
                });
                Ok(())
            }
            PacketType::NotificationAck => {
                ack_status = "acked";
                Ok(())
            }
            PacketType::DeviceStatus => {
                let legacy: DeviceStatusPayload = pkt.parse_payload()?;
                let up = DeviceStatusUpdatePayload {
                    online: legacy.online,
                    battery_percent: legacy.battery_level,
                    charging: legacy.battery_charging,
                    device_model: None,
                    connection_state: "connected".into(),
                    last_sync_unix: now,
                    wifi_connected: None,
                    wifi_ssid: None,
                    signal_strength_dbm: legacy.signal_strength,
                    active_plugins: legacy.active_plugins,
                };
                let rec = self.sync_store.upsert_device_status(peer_id, &up)?;
                let _ = self.events_tx.send(CoreEvent::DeviceStatusUpdated {
                    device_id: peer_id.to_owned(),
                    online: rec.online,
                    battery_percent: rec.battery_percent,
                    charging: rec.charging,
                    device_model: rec.device_model,
                    last_sync_unix: rec.last_sync_unix,
                    wifi_connected: rec.wifi_connected,
                    signal_strength_dbm: rec.signal_strength_dbm,
                });
                Ok(())
            }
            PacketType::DeviceStatusUpdate | PacketType::DeviceStatusResponse => {
                let up: DeviceStatusUpdatePayload = pkt.parse_payload()?;
                up.validate()?;
                let rec = self.sync_store.upsert_device_status(peer_id, &up)?;
                let _ = self.events_tx.send(CoreEvent::DeviceStatusUpdated {
                    device_id: peer_id.to_owned(),
                    online: rec.online,
                    battery_percent: rec.battery_percent,
                    charging: rec.charging,
                    device_model: rec.device_model,
                    last_sync_unix: rec.last_sync_unix,
                    wifi_connected: rec.wifi_connected,
                    signal_strength_dbm: rec.signal_strength_dbm,
                });
                Ok(())
            }
            PacketType::DeviceStatusRequest => {
                let _req: DeviceStatusRequestPayload = pkt.parse_payload()?;
                let local_status =
                    collect_local_device_status(self.plugins.enabled_capabilities().await);
                let resp_pkt = Packet::new_sync(
                    PacketType::DeviceStatusResponse,
                    self.identity.device_id(),
                    peer_id,
                    &local_status,
                )?;
                self.send_to_session(peer_id, resp_pkt).await?;
                Ok(())
            }
            PacketType::MediaMetadata => {
                let media: MediaMetadataPayload = pkt.parse_payload()?;
                media.validate()?;
                self.media_states
                    .write()
                    .await
                    .insert(peer_id.to_owned(), media.clone());
                let _ = self.events_tx.send(CoreEvent::MediaStateUpdated {
                    device_id: peer_id.to_owned(),
                    state: media,
                });
                Ok(())
            }
            PacketType::MediaControl | PacketType::MediaRequest => Ok(()),
            PacketType::BrowserUrlShare => {
                if !self.plugins.is_enabled("browser").await {
                    return Err(CoreError::PermissionDenied("browser plugin is disabled".into()));
                }
                let share: BrowserUrlSharePayload = pkt.parse_payload()?;
                share.validate()?;
                let title = share.title.clone().unwrap_or_else(|| share.url.clone());
                let _ = self.sync_store.record_shared_url(&SharedUrlRecord {
                    event_id: share.event_id.clone(),
                    device_id: peer_id.to_owned(),
                    direction: "inbound".into(),
                    url: share.url.clone(),
                    title: title.clone(),
                    opened: false,
                    timestamp_unix: now,
                });
                let _ = self.events_tx.send(CoreEvent::UrlShared {
                    device_id: peer_id.to_owned(),
                    event_id: share.event_id,
                    url: share.url,
                    title,
                    require_confirmation: true,
                });
                Ok(())
            }
            PacketType::TelephonyCallEvent => {
                if !self.plugins.is_enabled("telephony").await {
                    return Err(CoreError::PermissionDenied("telephony plugin is disabled".into()));
                }
                let call: TelephonyCallEventPayload = pkt.parse_payload()?;
                call.validate()?;
                let who = call
                    .caller_name
                    .clone()
                    .or(call.phone_number.clone())
                    .unwrap_or_else(|| "Unknown caller".into());
                let title = format!("Incoming Call ({})", call.state);
                let _ = self.sync_store.record_telephony_event(&TelephonyEventRecord {
                    event_id: call.event_id.clone(),
                    device_id: peer_id.to_owned(),
                    kind: "call".into(),
                    title: title.clone(),
                    body: who.clone(),
                    privacy_redacted: call.privacy_redacted,
                    timestamp_unix: call.timestamp_unix,
                });
                let _ = self.events_tx.send(CoreEvent::TelephonyEventReceived {
                    device_id: peer_id.to_owned(),
                    event_id: call.event_id,
                    kind: "call".into(),
                    title,
                    body: who,
                    privacy_redacted: call.privacy_redacted,
                    timestamp_unix: call.timestamp_unix,
                });
                Ok(())
            }
            PacketType::TelephonySmsEvent => {
                if !self.plugins.is_enabled("telephony").await {
                    return Err(CoreError::PermissionDenied("telephony plugin is disabled".into()));
                }
                let sms: TelephonySmsEventPayload = pkt.parse_payload()?;
                sms.validate()?;
                let body = if sms.privacy_redacted {
                    "[Content hidden by privacy filter]".to_owned()
                } else {
                    sms.body_preview.clone().unwrap_or_default()
                };
                let title = format!("SMS from {}", sms.sender);
                let _ = self.sync_store.record_telephony_event(&TelephonyEventRecord {
                    event_id: sms.event_id.clone(),
                    device_id: peer_id.to_owned(),
                    kind: "sms".into(),
                    title: title.clone(),
                    body: body.clone(),
                    privacy_redacted: sms.privacy_redacted,
                    timestamp_unix: sms.timestamp_unix,
                });
                let _ = self.events_tx.send(CoreEvent::TelephonyEventReceived {
                    device_id: peer_id.to_owned(),
                    event_id: sms.event_id,
                    kind: "sms".into(),
                    title,
                    body,
                    privacy_redacted: sms.privacy_redacted,
                    timestamp_unix: sms.timestamp_unix,
                });
                Ok(())
            }
            PacketType::StreamStart => {
                let req: StreamControlPayload = pkt.parse_payload()?;
                req.validate()?;
                let plugin_name = if req.kind == "camera" { "camera" } else { "screen_mirror" };
                if !self.plugins.is_enabled(plugin_name).await {
                    return Err(CoreError::PermissionDenied(format!("{plugin_name} plugin is disabled")));
                }
                self.active_streams.write().await.insert(
                    req.stream_id.clone(),
                    ActiveMediaStream {
                        stream_id: req.stream_id.clone(),
                        device_id: peer_id.to_owned(),
                        kind: req.kind.clone(),
                        active: true,
                        width: req.width,
                        height: req.height,
                        target_fps: req.fps,
                        seq: 0,
                        latency_ms: 0,
                        measured_fps: 0.0,
                        total_frames: 0,
                        total_bytes: 0,
                        started_at_unix: now,
                        latest_jpeg: Vec::new(),
                    },
                );
                let _ = self.events_tx.send(CoreEvent::StreamingStarted {
                    stream_id: req.stream_id,
                    device_id: peer_id.to_owned(),
                    kind: req.kind,
                    width: req.width,
                    height: req.height,
                    fps: req.fps,
                });
                Ok(())
            }
            PacketType::StreamStop => {
                let stop: StreamStatusPayload = pkt.parse_payload()?;
                self.active_streams.write().await.remove(&stop.stream_id);
                let _ = self.events_tx.send(CoreEvent::StreamingStopped {
                    stream_id: stop.stream_id,
                    device_id: peer_id.to_owned(),
                    kind: stop.kind,
                    reason: stop.reason.unwrap_or_else(|| "stopped by peer".into()),
                });
                Ok(())
            }
            PacketType::StreamStatus => {
                let st: StreamStatusPayload = pkt.parse_payload()?;
                if !st.active {
                    self.active_streams.write().await.remove(&st.stream_id);
                    let _ = self.events_tx.send(CoreEvent::StreamingStopped {
                        stream_id: st.stream_id,
                        device_id: peer_id.to_owned(),
                        kind: st.kind,
                        reason: st.reason.unwrap_or_else(|| "inactive".into()),
                    });
                }
                Ok(())
            }
            PacketType::RemoteInputConsent => {
                let c: RemoteInputConsentPayload = pkt.parse_payload()?;
                let sess = RemoteInputSession {
                    session_id: c.session_id.clone(),
                    device_id: peer_id.to_owned(),
                    active: c.granted && c.expires_at_unix > now,
                    expires_at_unix: c.expires_at_unix,
                    reason: c
                        .reason
                        .clone()
                        .unwrap_or_else(|| if c.granted { "granted".into() } else { "denied".into() }),
                };
                self.remote_input_sessions
                    .write()
                    .await
                    .insert(peer_id.to_owned(), sess.clone());
                let _ = self.events_tx.send(CoreEvent::RemoteInputSessionUpdated {
                    session_id: sess.session_id,
                    device_id: peer_id.to_owned(),
                    active: sess.active,
                    expires_at_unix: sess.expires_at_unix,
                    reason: sess.reason,
                });
                Ok(())
            }
            PacketType::RemoteInputStop => {
                let stop: RemoteInputStopPayload = pkt.parse_payload()?;
                self.remote_input_sessions.write().await.remove(peer_id);
                let _ = self.events_tx.send(CoreEvent::RemoteInputSessionUpdated {
                    session_id: stop.session_id,
                    device_id: peer_id.to_owned(),
                    active: false,
                    expires_at_unix: 0,
                    reason: stop.reason,
                });
                Ok(())
            }
            _ => Ok(()),
        };

        match outcome {
            Ok(()) => {
                if check_dedup {
                    let _ = self.sync_store.record_sync_event(&SyncEventRecord {
                        event_id: event_id.clone(),
                        source_device_id: peer_id.to_owned(),
                        destination_device_id: self.identity.device_id().to_owned(),
                        event_type: event_type.clone(),
                        timestamp_unix: pkt.timestamp,
                        direction: "inbound".into(),
                        status: ack_status.into(),
                        summary,
                        created_at: now,
                    });
                    if !matches!(
                        pkt.packet_type,
                        PacketType::ClipboardAck
                            | PacketType::NotificationAck
                            | PacketType::DeviceStatusResponse
                    ) {
                        self.send_sync_ack(peer_id, &event_id, &event_type, ack_status)
                            .await;
                    }
                }
                Ok(())
            }
            Err(e) => {
                let msg = e.to_string();
                let code = match &e {
                    CoreError::PermissionDenied(_) => "permission_denied",
                    CoreError::Validation(_) | CoreError::Protocol(_) => "invalid_payload",
                    _ => "internal_error",
                };
                if check_dedup {
                    let _ = self.sync_store.record_sync_event(&SyncEventRecord {
                        event_id: event_id.clone(),
                        source_device_id: peer_id.to_owned(),
                        destination_device_id: self.identity.device_id().to_owned(),
                        event_type: event_type.clone(),
                        timestamp_unix: pkt.timestamp,
                        direction: "inbound".into(),
                        status: "rejected".into(),
                        summary: msg.clone(),
                        created_at: now,
                    });
                }
                self.send_sync_error(peer_id, &event_id, &event_type, code, &msg)
                    .await;
                Ok(())
            }
        }
    }

    async fn send_sync_ack(&self, peer_id: &str, event_id: &str, event_type: &str, status: &str) {
        let ack = SyncEventAckPayload {
            event_id: event_id.to_owned(),
            event_type: event_type.to_owned(),
            status: status.to_owned(),
        };
        if let Ok(pkt) = Packet::new_sync(
            PacketType::SyncEventAck,
            self.identity.device_id(),
            peer_id,
            &ack,
        ) {
            let _ = self.send_to_session(peer_id, pkt).await;
        }
    }

    async fn send_sync_error(
        &self,
        peer_id: &str,
        event_id: &str,
        event_type: &str,
        code: &str,
        message: &str,
    ) {
        let err = SyncEventErrorPayload {
            event_id: event_id.to_owned(),
            event_type: event_type.to_owned(),
            code: code.to_owned(),
            message: message.to_owned(),
        };
        if let Ok(pkt) = Packet::new_sync(
            PacketType::SyncEventError,
            self.identity.device_id(),
            peer_id,
            &err,
        ) {
            let _ = self.send_to_session(peer_id, pkt).await;
        }
    }

    async fn handle_inbound_binary_stream(
        self: &Arc<Self>,
        mut tls_stream: tokio_rustls::server::TlsStream<TcpStream>,
        remote_addr: SocketAddr,
        first4: [u8; 4],
    ) -> Result<(), CoreError> {
        let peer_cert_der = tls_stream
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|certs| certs.first())
            .map(|c| c.as_ref().to_vec())
            .ok_or_else(|| CoreError::ConnectionRejected("binary stream has no peer cert".into()))?;
        let peer_fp = sha256_hex(&peer_cert_der);
        let trusted = self
            .trust_store
            .find_trusted_by_fingerprint(&peer_fp)?
            .ok_or_else(|| {
                CoreError::PermissionDenied("untrusted peer attempted binary stream".into())
            })?;
        let peer_id = trusted.device_id;

        let mut hdr_buf = [0u8; BINARY_STREAM_HEADER_LEN];
        hdr_buf[0..4].copy_from_slice(&first4);
        tls_stream.read_exact(&mut hdr_buf[4..]).await?;
        let header = BinaryStreamHeader::decode(&hdr_buf)?;
        let transfer_id = Uuid::from_bytes(header.transfer_id).to_string();

        if (header.flags & BINARY_FLAG_PULL) != 0 {
            let pending = self.file_transfer.get_outbound(&transfer_id).ok_or_else(|| {
                CoreError::Validation(format!("no outbound transfer {transfer_id} for pull"))
            })?;
            let resume_offset = header.payload_len.min(pending.file_size);
            let remaining = pending.file_size - resume_offset;
            let resp_hdr = BinaryStreamHeader {
                version: 1,
                flags: BINARY_FLAG_PUSH,
                transfer_id: header.transfer_id,
                payload_len: remaining,
            };
            tls_stream.write_all(&resp_hdr.encode()).await?;
            tls_stream.flush().await?;

            let eng = Arc::clone(self);
            let pid = peer_id.clone();
            let tid = transfer_id.clone();
            let total_size = pending.file_size;
            let res = self
                .file_transfer
                .send_to_stream(
                    &peer_id,
                    &transfer_id,
                    resume_offset,
                    false,
                    &mut tls_stream,
                    move |sent, total| {
                        let _ = eng.events_tx.send(CoreEvent::TransferProgress {
                            transfer_id: tid.clone(),
                            device_id: pid.clone(),
                            bytes_transferred: sent,
                            total_bytes: total,
                            state: "active".into(),
                        });
                    },
                )
                .await;

            match res {
                Ok(prog) => {
                    let _ = self.events_tx.send(CoreEvent::TransferProgress {
                        transfer_id: transfer_id.clone(),
                        device_id: peer_id.clone(),
                        bytes_transferred: prog.bytes_transferred,
                        total_bytes: total_size,
                        state: "completed".into(),
                    });
                    let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                        transfer_id,
                        device_id: peer_id,
                        success: true,
                    });
                }
                Err(e) => {
                    debug!(%remote_addr, "pull stream ended: {e}");
                    let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                        transfer_id,
                        device_id: peer_id,
                        success: false,
                    });
                }
            }
            return Ok(());
        }

        // Inbound PUSH stream from peer -> 404OS.
        let eng = Arc::clone(self);
        let pid = peer_id.clone();
        let tid = transfer_id.clone();
        let res = self
            .file_transfer
            .receive_from_stream(&peer_id, header, &mut tls_stream, move |recv, total| {
                let _ = eng.events_tx.send(CoreEvent::TransferProgress {
                    transfer_id: tid.clone(),
                    device_id: pid.clone(),
                    bytes_transferred: recv,
                    total_bytes: total,
                    state: "active".into(),
                });
            })
            .await;

        match res {
            Ok(comp) => {
                let _ = self.events_tx.send(CoreEvent::TransferProgress {
                    transfer_id: transfer_id.clone(),
                    device_id: peer_id.clone(),
                    bytes_transferred: comp.bytes_transferred,
                    total_bytes: comp.bytes_transferred,
                    state: "completed".into(),
                });
                let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                    transfer_id: transfer_id.clone(),
                    device_id: peer_id.clone(),
                    success: comp.verified,
                });
                if let Ok(comp_pkt) = Packet::new_sync(
                    PacketType::FileTransferComplete,
                    self.identity.device_id(),
                    &peer_id,
                    &comp,
                ) {
                    let _ = self.send_to_session(&peer_id, comp_pkt).await;
                }
            }
            Err(e) => {
                let err_msg = e.to_string();
                let is_paused = err_msg.contains("paused");
                let _ = self.events_tx.send(CoreEvent::TransferCompleted {
                    transfer_id: transfer_id.clone(),
                    device_id: peer_id.clone(),
                    success: false,
                });
                if !is_paused {
                    let comp = FileTransferCompletePayload {
                        transfer_id,
                        sha256: String::new(),
                        bytes_transferred: 0,
                        verified: false,
                        error: Some(err_msg),
                    };
                    if let Ok(comp_pkt) = Packet::new_sync(
                        PacketType::FileTransferComplete,
                        self.identity.device_id(),
                        &peer_id,
                        &comp,
                    ) {
                        let _ = self.send_to_session(&peer_id, comp_pkt).await;
                    }
                }
            }
        }
        Ok(())
    }

    async fn spawn_pull_transfer(
        self: &Arc<Self>,
        peer_id: String,
        transfer_id: String,
        stream_port: u16,
        resume_offset: u64,
    ) {
        let eng = Arc::clone(self);
        tokio::spawn(async move {
            let sess = eng.sessions.read().await.get(&peer_id).cloned();
            let Some(sess) = sess else { return };
            let Some(base_addr) = sess.peer_addr else { return };
            let target_addr = SocketAddr::new(base_addr.ip(), stream_port);

            let timeout_dur = Duration::from_secs(eng.config.connection_timeout_secs.max(2));
            let Ok(Ok(tcp)) = time::timeout(timeout_dur, TcpStream::connect(target_addr)).await else {
                return;
            };
            let Ok(client_cfg) = build_client_config(&eng.identity, Some(sess.peer_fingerprint)) else {
                return;
            };
            let connector = TlsConnector::from(client_cfg);
            let Ok(sni) = ServerName::try_from("404connect.local".to_owned()) else {
                return;
            };
            let Ok(Ok(mut tls)) = time::timeout(timeout_dur, connector.connect(sni, tcp)).await else {
                return;
            };

            let eng_prog = Arc::clone(&eng);
            let pid_prog = peer_id.clone();
            let tid_prog = transfer_id.clone();
            let res = eng
                .file_transfer
                .pull_from_stream(
                    &peer_id,
                    &transfer_id,
                    resume_offset,
                    &mut tls,
                    move |recv, total| {
                        let _ = eng_prog.events_tx.send(CoreEvent::TransferProgress {
                            transfer_id: tid_prog.clone(),
                            device_id: pid_prog.clone(),
                            bytes_transferred: recv,
                            total_bytes: total,
                            state: "active".into(),
                        });
                    },
                )
                .await;

            match res {
                Ok(comp) => {
                    let _ = eng.events_tx.send(CoreEvent::TransferProgress {
                        transfer_id: transfer_id.clone(),
                        device_id: peer_id.clone(),
                        bytes_transferred: comp.bytes_transferred,
                        total_bytes: comp.bytes_transferred,
                        state: "completed".into(),
                    });
                    let _ = eng.events_tx.send(CoreEvent::TransferCompleted {
                        transfer_id: transfer_id.clone(),
                        device_id: peer_id.clone(),
                        success: comp.verified,
                    });
                    if let Ok(pkt) = Packet::new_sync(
                        PacketType::FileTransferComplete,
                        eng.identity.device_id(),
                        &peer_id,
                        &comp,
                    ) {
                        let _ = eng.send_to_session(&peer_id, pkt).await;
                    }
                }
                Err(e) => {
                    let _ = eng.events_tx.send(CoreEvent::TransferCompleted {
                        transfer_id: transfer_id.clone(),
                        device_id: peer_id.clone(),
                        success: false,
                    });
                    let comp = FileTransferCompletePayload {
                        transfer_id,
                        sha256: String::new(),
                        bytes_transferred: 0,
                        verified: false,
                        error: Some(e.to_string()),
                    };
                    if let Ok(pkt) = Packet::new_sync(
                        PacketType::FileTransferComplete,
                        eng.identity.device_id(),
                        &peer_id,
                        &comp,
                    ) {
                        let _ = eng.send_to_session(&peer_id, pkt).await;
                    }
                }
            }
        });
    }

    async fn handle_inbound_media_stream(
        self: &Arc<Self>,
        mut tls_stream: tokio_rustls::server::TlsStream<TcpStream>,
        _remote_addr: SocketAddr,
        first4: [u8; 4],
    ) -> Result<(), CoreError> {
        let peer_cert_der = tls_stream
            .get_ref()
            .1
            .peer_certificates()
            .and_then(|certs| certs.first())
            .map(|c| c.as_ref().to_vec())
            .ok_or_else(|| CoreError::ConnectionRejected("media stream has no peer cert".into()))?;
        let peer_fp = sha256_hex(&peer_cert_der);
        let trusted = self
            .trust_store
            .find_trusted_by_fingerprint(&peer_fp)?
            .ok_or_else(|| {
                CoreError::PermissionDenied("untrusted peer attempted 404S media stream".into())
            })?;
        let peer_id = trusted.device_id;

        let mut hdr_buf = [0u8; MEDIA_STREAM_HEADER_LEN];
        hdr_buf[0..4].copy_from_slice(&first4);
        tls_stream.read_exact(&mut hdr_buf[4..]).await?;
        let header = MediaStreamHeader::decode(&hdr_buf)?;
        let stream_id = Uuid::from_bytes(header.stream_id).to_string();
        let kind = if header.kind == MEDIA_KIND_CAMERA {
            "camera"
        } else {
            "screen"
        };
        let plugin_name = if header.kind == MEDIA_KIND_CAMERA {
            "camera"
        } else {
            "screen_mirror"
        };
        if !self.plugins.is_enabled(plugin_name).await {
            return Err(CoreError::PermissionDenied(format!("{plugin_name} plugin is disabled")));
        }

        // Ensure a stream entry exists if peer initiated 404S right after handshake
        {
            let mut guard = self.active_streams.write().await;
            guard.entry(stream_id.clone()).or_insert_with(|| ActiveMediaStream {
                stream_id: stream_id.clone(),
                device_id: peer_id.clone(),
                kind: kind.to_owned(),
                active: true,
                width: 0,
                height: 0,
                target_fps: 24,
                seq: 0,
                latency_ms: 0,
                measured_fps: 0.0,
                total_frames: 0,
                total_bytes: 0,
                started_at_unix: Utc::now().timestamp(),
                latest_jpeg: Vec::new(),
            });
        }

        let started_instant = std::time::Instant::now();
        let mut fhdr_buf = [0u8; MEDIA_FRAME_HEADER_LEN];
        loop {
            match tls_stream.read_exact(&mut fhdr_buf).await {
                Ok(_) => {}
                Err(_) => break,
            }
            let fhdr = match MediaFrameHeader::decode(&fhdr_buf) {
                Ok(h) => h,
                Err(_) => break,
            };
            let mut frame = vec![0u8; fhdr.payload_len as usize];
            if tls_stream.read_exact(&mut frame).await.is_err() {
                break;
            }
            let now_ms = Utc::now().timestamp_millis().max(0) as u64;
            let latency_ms = now_ms.saturating_sub(fhdr.timestamp_ms).min(10_000);
            let elapsed_secs = started_instant.elapsed().as_secs_f64().max(0.05);

            let (measured_fps, total_frames) = {
                let mut guard = self.active_streams.write().await;
                let Some(entry) = guard.get_mut(&stream_id) else {
                    break;
                };
                if entry.device_id != peer_id || !entry.active {
                    break;
                }
                entry.seq = fhdr.seq;
                entry.width = fhdr.width;
                entry.height = fhdr.height;
                entry.latency_ms = latency_ms;
                entry.total_frames += 1;
                entry.total_bytes += fhdr.payload_len as u64;
                entry.measured_fps = (entry.total_frames as f64 / elapsed_secs).min(120.0);
                entry.latest_jpeg = frame;
                (entry.measured_fps, entry.total_frames)
            };
            if total_frames == 1 || total_frames % 1 == 0 {
                let _ = self.events_tx.send(CoreEvent::StreamFrameReady {
                    stream_id: stream_id.clone(),
                    device_id: peer_id.clone(),
                    kind: kind.to_owned(),
                    seq: fhdr.seq,
                    width: fhdr.width,
                    height: fhdr.height,
                    latency_ms,
                    measured_fps,
                });
            }
        }

        self.active_streams.write().await.remove(&stream_id);
        let _ = self.events_tx.send(CoreEvent::StreamingStopped {
            stream_id,
            device_id: peer_id,
            kind: kind.to_owned(),
            reason: "stream ended".into(),
        });
        Ok(())
    }

    async fn run_dbus_notification_closed_listener(
        self: Arc<Self>,
        mut sd: watch::Receiver<bool>,
    ) {
        let Ok(Ok(conn)) =
            time::timeout(Duration::from_secs(2), zbus::Connection::session()).await
        else {
            return;
        };
        let Ok(proxy) = zbus::Proxy::new(
            &conn,
            "org.freedesktop.Notifications",
            "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications",
        )
        .await
        else {
            return;
        };
        let Ok(mut stream) = proxy.receive_signal("NotificationClosed").await else {
            return;
        };

        use zbus::export::ordered_stream::OrderedStreamExt;
        loop {
            tokio::select! {
                changed = sd.changed() => {
                    if changed.is_err() || *sd.borrow() {
                        break;
                    }
                }
                maybe_sig = stream.next() => {
                    let Some(msg) = maybe_sig else { break };
                    if let Ok((desktop_id, reason)) = msg.body().deserialize::<(u32, u32)>() {
                        // Reason 2 = dismissed by user.
                        if reason == 2 {
                            if let Ok(Some(rec)) = self.sync_store.find_notification_by_desktop_id(desktop_id) {
                                let _ = self.dismiss_notification(&rec.device_id, &rec.notification_id).await;
                            }
                        }
                    }
                }
            }
        }
    }

    async fn send_to_session(&self, peer_id: &str, pkt: Packet) -> Result<(), CoreError> {
        let tx = {
            let guard = self.sessions.read().await;
            guard
                .get(peer_id)
                .map(|s| s.tx.clone())
                .ok_or_else(|| CoreError::DeviceNotFound(peer_id.to_owned()))?
        };
        tx.send(SessionCommand::Send(pkt))
            .await
            .map_err(|_| CoreError::ConnectionRejected("session closed".into()))?;
        Ok(())
    }
}

enum SessionTransition {
    PromotedToTrusted,
    Disconnect(String),
}
