use connect_device::DeviceRecord;
use connect_protocol::MediaMetadataPayload;

/// Events emitted by the core engine for D-Bus or other decoupled UI/system observers.
#[derive(Debug, Clone)]
pub enum CoreEvent {
    DeviceDiscovered {
        device: DeviceRecord,
    },
    DeviceConnected {
        device_id: String,
        device_name: String,
    },
    DeviceDisconnected {
        device_id: String,
        reason: String,
    },
    PairingRequested {
        device_id: String,
        device_name: String,
        verification_code: String,
        expires_at: i64,
    },
    DevicePaired {
        device_id: String,
        device_name: String,
    },
    DeviceUnpaired {
        device_id: String,
    },
    PluginStateChanged {
        plugin_name: String,
        enabled: bool,
    },
    TransferStarted {
        transfer_id: String,
        device_id: String,
        file_name: String,
        total_bytes: u64,
    },
    TransferProgress {
        transfer_id: String,
        device_id: String,
        bytes_transferred: u64,
        total_bytes: u64,
        state: String,
    },
    TransferCompleted {
        transfer_id: String,
        device_id: String,
        success: bool,
    },
    ClipboardUpdated {
        device_id: String,
        event_id: String,
        text: String,
        content_hash: String,
        source_origin: String,
    },
    NotificationReceived {
        device_id: String,
        notification_id: String,
        app_name: String,
        package_name: String,
        title: String,
        body: Option<String>,
        posted_at: i64,
        privacy_redacted: bool,
    },
    NotificationDismissed {
        device_id: String,
        notification_id: String,
        reason: String,
    },
    DeviceStatusUpdated {
        device_id: String,
        online: bool,
        battery_percent: Option<u8>,
        charging: Option<bool>,
        device_model: Option<String>,
        last_sync_unix: i64,
        wifi_connected: Option<bool>,
        signal_strength_dbm: Option<i32>,
    },
    MediaStateUpdated {
        device_id: String,
        state: MediaMetadataPayload,
    },
    DeviceRenamed {
        device_id: String,
        new_name: String,
    },
    UrlShared {
        device_id: String,
        event_id: String,
        url: String,
        title: String,
        require_confirmation: bool,
    },
    TelephonyEventReceived {
        device_id: String,
        event_id: String,
        kind: String,
        title: String,
        body: String,
        privacy_redacted: bool,
        timestamp_unix: i64,
    },
    StreamingStarted {
        stream_id: String,
        device_id: String,
        kind: String,
        width: u16,
        height: u16,
        fps: u8,
    },
    StreamingStopped {
        stream_id: String,
        device_id: String,
        kind: String,
        reason: String,
    },
    StreamFrameReady {
        stream_id: String,
        device_id: String,
        kind: String,
        seq: u64,
        width: u16,
        height: u16,
        latency_ms: u64,
        measured_fps: f64,
    },
    RemoteInputSessionUpdated {
        session_id: String,
        device_id: String,
        active: bool,
        expires_at_unix: i64,
        reason: String,
    },
}
