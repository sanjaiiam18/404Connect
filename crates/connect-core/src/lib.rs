pub mod clipboard;
pub mod config;
pub mod device_status;
pub mod engine;
pub mod error;
pub mod events;
pub mod file_transfer;
pub mod notifications;
pub mod plugin;
pub mod streaming;
pub mod sync_store;
pub mod transport;

pub use clipboard::{
    clipboard_sha256, is_sensitive_clipboard_text, ClipboardAdapter, ClipboardSyncCoordinator,
    MemoryClipboardAdapter, SystemClipboardAdapter,
};
pub use config::{CoreConfig, DEFAULT_TCP_PORT, DEFAULT_UDP_PORT};
pub use device_status::collect_local_device_status;
pub use engine::{ConnectEngine, ConnectionStatusSummary};
pub use error::CoreError;
pub use events::CoreEvent;
pub use file_transfer::{compute_file_sha256, FileTransferService};
pub use notifications::{
    DbusNotificationPresenter, MemoryNotificationPresenter, NotificationPresenter,
    NotificationSyncService,
};
pub use plugin::{ConnectPlugin, PluginManager, PluginStatus};
pub use streaming::{
    probe_linux_camera_capabilities, ActiveMediaStream, LinuxCameraProbe, RemoteInputSession,
    StreamSessionSummary,
};
pub use sync_store::{
    ClipboardEventRecord, DeviceStatusRecord, NotificationRecord, SharedUrlRecord,
    SyncEventRecord, SyncPreferencesRecord, SyncStore, TelephonyEventRecord, TransferRecord,
    GLOBAL_PREFS_DEVICE_ID,
};
