use std::fs;
use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use connect_protocol::DeviceStatusUpdatePayload;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::CoreError;

pub const GLOBAL_PREFS_DEVICE_ID: &str = "__global__";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncEventRecord {
    pub event_id: String,
    pub source_device_id: String,
    pub destination_device_id: String,
    pub event_type: String,
    pub timestamp_unix: i64,
    pub direction: String,
    pub status: String,
    pub summary: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardEventRecord {
    pub event_id: String,
    pub device_id: String,
    pub direction: String,
    pub content_hash: String,
    pub byte_len: u64,
    pub source_origin: String,
    pub applied: bool,
    pub timestamp_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferRecord {
    pub transfer_id: String,
    pub device_id: String,
    pub direction: String,
    pub file_name: String,
    pub local_path: String,
    pub file_size: u64,
    pub bytes_transferred: u64,
    pub expected_sha256: String,
    pub actual_sha256: Option<String>,
    pub verified: bool,
    pub state: String,
    pub batch_id: Option<String>,
    pub error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationRecord {
    pub notification_id: String,
    pub device_id: String,
    pub app_name: String,
    pub package_name: String,
    pub title: String,
    pub body_preview: Option<String>,
    pub desktop_id: Option<u32>,
    pub dismissed: bool,
    pub privacy_redacted: bool,
    pub posted_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceStatusRecord {
    pub device_id: String,
    pub online: bool,
    pub battery_percent: Option<u8>,
    pub charging: Option<bool>,
    pub device_model: Option<String>,
    pub connection_state: String,
    pub last_sync_unix: i64,
    pub wifi_connected: Option<bool>,
    pub wifi_ssid: Option<String>,
    pub signal_strength_dbm: Option<i32>,
    pub active_plugins: Vec<String>,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedUrlRecord {
    pub event_id: String,
    pub device_id: String,
    pub direction: String,
    pub url: String,
    pub title: String,
    pub opened: bool,
    pub timestamp_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelephonyEventRecord {
    pub event_id: String,
    pub device_id: String,
    pub kind: String,
    pub title: String,
    pub body: String,
    pub privacy_redacted: bool,
    pub timestamp_unix: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncPreferencesRecord {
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
    pub updated_at: i64,
}

impl SyncPreferencesRecord {
    pub fn default_for(device_id: impl Into<String>, download_dir: impl Into<String>) -> Self {
        Self {
            device_id: device_id.into(),
            clipboard_enabled: true,
            clipboard_max_bytes: 32 * 1024,
            file_transfer_enabled: true,
            download_dir: download_dir.into(),
            auto_accept_files: true,
            notifications_enabled: true,
            notification_show_body: true,
            notification_sync_dismiss: true,
            blocked_packages: Vec::new(),
            device_status_enabled: true,
            updated_at: Utc::now().timestamp(),
        }
    }
}

/// SQLite persistence layer for Phase 3 synchronization metadata, transfers,
/// mirrored notifications, device status telemetry, and feature preferences.
pub struct SyncStore {
    conn: Mutex<Connection>,
    default_download_dir: String,
}

impl SyncStore {
    pub fn open(db_path: impl AsRef<Path>, default_download_dir: impl AsRef<Path>) -> Result<Self, CoreError> {
        let path = db_path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(path)
            .map_err(|e| CoreError::Database(format!("failed to open sync.db: {e}")))?;

        #[cfg(unix)]
        if path.exists() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;

             CREATE TABLE IF NOT EXISTS sync_events (
                 event_id TEXT PRIMARY KEY,
                 source_device_id TEXT NOT NULL,
                 destination_device_id TEXT NOT NULL,
                 event_type TEXT NOT NULL,
                 timestamp_unix INTEGER NOT NULL,
                 direction TEXT NOT NULL,
                 status TEXT NOT NULL,
                 summary TEXT NOT NULL DEFAULT '',
                 created_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_sync_events_created ON sync_events(created_at DESC);

             CREATE TABLE IF NOT EXISTS clipboard_events (
                 event_id TEXT PRIMARY KEY,
                 device_id TEXT NOT NULL,
                 direction TEXT NOT NULL,
                 content_hash TEXT NOT NULL,
                 byte_len INTEGER NOT NULL,
                 source_origin TEXT NOT NULL,
                 applied INTEGER NOT NULL,
                 timestamp_unix INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_clipboard_events_ts ON clipboard_events(timestamp_unix DESC);

             CREATE TABLE IF NOT EXISTS transfers (
                 transfer_id TEXT PRIMARY KEY,
                 device_id TEXT NOT NULL,
                 direction TEXT NOT NULL,
                 file_name TEXT NOT NULL,
                 local_path TEXT NOT NULL,
                 file_size INTEGER NOT NULL,
                 bytes_transferred INTEGER NOT NULL,
                 expected_sha256 TEXT NOT NULL,
                 actual_sha256 TEXT,
                 verified INTEGER NOT NULL DEFAULT 0,
                 state TEXT NOT NULL,
                 batch_id TEXT,
                 error TEXT,
                 created_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_transfers_updated ON transfers(updated_at DESC);

             CREATE TABLE IF NOT EXISTS notifications (
                 notification_id TEXT NOT NULL,
                 device_id TEXT NOT NULL,
                 app_name TEXT NOT NULL,
                 package_name TEXT NOT NULL,
                 title TEXT NOT NULL,
                 body_preview TEXT,
                 desktop_id INTEGER,
                 dismissed INTEGER NOT NULL DEFAULT 0,
                 privacy_redacted INTEGER NOT NULL DEFAULT 0,
                 posted_at INTEGER NOT NULL,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (device_id, notification_id)
             );
             CREATE INDEX IF NOT EXISTS idx_notifications_updated ON notifications(updated_at DESC);

             CREATE TABLE IF NOT EXISTS device_status (
                 device_id TEXT PRIMARY KEY,
                 online INTEGER NOT NULL,
                 battery_percent INTEGER,
                 charging INTEGER,
                 device_model TEXT,
                 connection_state TEXT NOT NULL,
                 last_sync_unix INTEGER NOT NULL,
                 wifi_connected INTEGER,
                 wifi_ssid TEXT,
                 signal_strength_dbm INTEGER,
                 active_plugins_json TEXT NOT NULL DEFAULT '[]',
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS sync_preferences (
                 device_id TEXT PRIMARY KEY,
                 clipboard_enabled INTEGER NOT NULL DEFAULT 1,
                 clipboard_max_bytes INTEGER NOT NULL DEFAULT 32768,
                 file_transfer_enabled INTEGER NOT NULL DEFAULT 1,
                 download_dir TEXT NOT NULL,
                 auto_accept_files INTEGER NOT NULL DEFAULT 1,
                 notifications_enabled INTEGER NOT NULL DEFAULT 1,
                 notification_show_body INTEGER NOT NULL DEFAULT 1,
                 notification_sync_dismiss INTEGER NOT NULL DEFAULT 1,
                 blocked_packages_json TEXT NOT NULL DEFAULT '[]',
                 device_status_enabled INTEGER NOT NULL DEFAULT 1,
                 updated_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS schema_migrations (
                 version INTEGER PRIMARY KEY,
                 applied_at INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS shared_urls (
                 event_id TEXT PRIMARY KEY,
                 device_id TEXT NOT NULL,
                 direction TEXT NOT NULL,
                 url TEXT NOT NULL,
                 title TEXT NOT NULL DEFAULT '',
                 opened INTEGER NOT NULL DEFAULT 0,
                 timestamp_unix INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_shared_urls_ts ON shared_urls(timestamp_unix DESC);

             CREATE TABLE IF NOT EXISTS telephony_events (
                 event_id TEXT PRIMARY KEY,
                 device_id TEXT NOT NULL,
                 kind TEXT NOT NULL,
                 title TEXT NOT NULL,
                 body TEXT NOT NULL DEFAULT '',
                 privacy_redacted INTEGER NOT NULL DEFAULT 0,
                 timestamp_unix INTEGER NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_telephony_ts ON telephony_events(timestamp_unix DESC);
             INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (2, strftime('%s', 'now'));",
        )
        .map_err(|e| CoreError::Database(format!("failed to initialize sync.db schema: {e}")))?;

        let dl_dir = default_download_dir.as_ref().display().to_string();
        let store = Self {
            conn: Mutex::new(conn),
            default_download_dir: dl_dir.clone(),
        };
        // Ensure global defaults row exists.
        let _ = store.get_preferences(GLOBAL_PREFS_DEVICE_ID)?;
        Ok(store)
    }

    pub fn has_sync_event(&self, event_id: &str) -> Result<bool, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let exists: Option<i64> = conn
            .query_row(
                "SELECT 1 FROM sync_events WHERE event_id = ?1 LIMIT 1",
                params![event_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)?;
        Ok(exists.is_some())
    }

    pub fn record_sync_event(&self, rec: &SyncEventRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO sync_events (
                event_id, source_device_id, destination_device_id, event_type,
                timestamp_unix, direction, status, summary, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(event_id) DO UPDATE SET
                status = excluded.status,
                summary = excluded.summary",
            params![
                rec.event_id,
                rec.source_device_id,
                rec.destination_device_id,
                rec.event_type,
                rec.timestamp_unix,
                rec.direction,
                rec.status,
                rec.summary,
                rec.created_at,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn list_sync_events(&self, limit: usize) -> Result<Vec<SyncEventRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT event_id, source_device_id, destination_device_id, event_type,
                        timestamp_unix, direction, status, summary, created_at
                 FROM sync_events
                 ORDER BY created_at DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(SyncEventRecord {
                    event_id: r.get(0)?,
                    source_device_id: r.get(1)?,
                    destination_device_id: r.get(2)?,
                    event_type: r.get(3)?,
                    timestamp_unix: r.get(4)?,
                    direction: r.get(5)?,
                    status: r.get(6)?,
                    summary: r.get(7)?,
                    created_at: r.get(8)?,
                })
            })
            .map_err(db_err)?;
        collect_rows(rows)
    }

    pub fn record_clipboard_event(&self, rec: &ClipboardEventRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT OR REPLACE INTO clipboard_events (
                event_id, device_id, direction, content_hash, byte_len,
                source_origin, applied, timestamp_unix
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                rec.event_id,
                rec.device_id,
                rec.direction,
                rec.content_hash,
                rec.byte_len as i64,
                rec.source_origin,
                if rec.applied { 1 } else { 0 },
                rec.timestamp_unix,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn list_clipboard_events(&self, limit: usize) -> Result<Vec<ClipboardEventRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT event_id, device_id, direction, content_hash, byte_len,
                        source_origin, applied, timestamp_unix
                 FROM clipboard_events
                 ORDER BY timestamp_unix DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                let applied: i64 = r.get(6)?;
                let len: i64 = r.get(4)?;
                Ok(ClipboardEventRecord {
                    event_id: r.get(0)?,
                    device_id: r.get(1)?,
                    direction: r.get(2)?,
                    content_hash: r.get(3)?,
                    byte_len: len.max(0) as u64,
                    source_origin: r.get(5)?,
                    applied: applied != 0,
                    timestamp_unix: r.get(7)?,
                })
            })
            .map_err(db_err)?;
        collect_rows(rows)
    }

    pub fn upsert_transfer(&self, rec: &TransferRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO transfers (
                transfer_id, device_id, direction, file_name, local_path, file_size,
                bytes_transferred, expected_sha256, actual_sha256, verified, state,
                batch_id, error, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
             ON CONFLICT(transfer_id) DO UPDATE SET
                local_path = excluded.local_path,
                bytes_transferred = excluded.bytes_transferred,
                actual_sha256 = excluded.actual_sha256,
                verified = excluded.verified,
                state = excluded.state,
                error = excluded.error,
                updated_at = excluded.updated_at",
            params![
                rec.transfer_id,
                rec.device_id,
                rec.direction,
                rec.file_name,
                rec.local_path,
                rec.file_size as i64,
                rec.bytes_transferred as i64,
                rec.expected_sha256,
                rec.actual_sha256,
                if rec.verified { 1 } else { 0 },
                rec.state,
                rec.batch_id,
                rec.error,
                rec.created_at,
                rec.updated_at,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn update_transfer_progress(
        &self,
        transfer_id: &str,
        bytes_transferred: u64,
        state: &str,
        error: Option<&str>,
    ) -> Result<(), CoreError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "UPDATE transfers
             SET bytes_transferred = ?1, state = ?2, error = ?3, updated_at = ?4
             WHERE transfer_id = ?5",
            params![bytes_transferred as i64, state, error, now, transfer_id],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn complete_transfer(
        &self,
        transfer_id: &str,
        bytes_transferred: u64,
        local_path: &str,
        actual_sha256: Option<&str>,
        verified: bool,
        state: &str,
        error: Option<&str>,
    ) -> Result<(), CoreError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "UPDATE transfers
             SET bytes_transferred = ?1, local_path = ?2, actual_sha256 = ?3,
                 verified = ?4, state = ?5, error = ?6, updated_at = ?7
             WHERE transfer_id = ?8",
            params![
                bytes_transferred as i64,
                local_path,
                actual_sha256,
                if verified { 1 } else { 0 },
                state,
                error,
                now,
                transfer_id,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn get_transfer(&self, transfer_id: &str) -> Result<Option<TransferRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.query_row(
            "SELECT transfer_id, device_id, direction, file_name, local_path, file_size,
                    bytes_transferred, expected_sha256, actual_sha256, verified, state,
                    batch_id, error, created_at, updated_at
             FROM transfers WHERE transfer_id = ?1",
            params![transfer_id],
            decode_transfer_row,
        )
        .optional()
        .map_err(db_err)
    }

    pub fn list_transfers(&self, limit: usize) -> Result<Vec<TransferRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT transfer_id, device_id, direction, file_name, local_path, file_size,
                        bytes_transferred, expected_sha256, actual_sha256, verified, state,
                        batch_id, error, created_at, updated_at
                 FROM transfers
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![limit as i64], decode_transfer_row)
            .map_err(db_err)?;
        collect_rows(rows)
    }

    pub fn upsert_notification(&self, rec: &NotificationRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO notifications (
                notification_id, device_id, app_name, package_name, title,
                body_preview, desktop_id, dismissed, privacy_redacted, posted_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
             ON CONFLICT(device_id, notification_id) DO UPDATE SET
                app_name = excluded.app_name,
                title = excluded.title,
                body_preview = excluded.body_preview,
                desktop_id = COALESCE(excluded.desktop_id, notifications.desktop_id),
                dismissed = excluded.dismissed,
                privacy_redacted = excluded.privacy_redacted,
                updated_at = excluded.updated_at",
            params![
                rec.notification_id,
                rec.device_id,
                rec.app_name,
                rec.package_name,
                rec.title,
                rec.body_preview,
                rec.desktop_id.map(|v| v as i64),
                if rec.dismissed { 1 } else { 0 },
                if rec.privacy_redacted { 1 } else { 0 },
                rec.posted_at,
                rec.updated_at,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }

    pub fn mark_notification_dismissed(
        &self,
        device_id: &str,
        notification_id: &str,
    ) -> Result<Option<NotificationRecord>, CoreError> {
        let now = Utc::now().timestamp();
        let rec = self.get_notification(device_id, notification_id)?;
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "UPDATE notifications SET dismissed = 1, updated_at = ?1
             WHERE device_id = ?2 AND notification_id = ?3",
            params![now, device_id, notification_id],
        )
        .map_err(db_err)?;
        Ok(rec)
    }

    pub fn find_notification_by_desktop_id(
        &self,
        desktop_id: u32,
    ) -> Result<Option<NotificationRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.query_row(
            "SELECT notification_id, device_id, app_name, package_name, title,
                    body_preview, desktop_id, dismissed, privacy_redacted, posted_at, updated_at
             FROM notifications WHERE desktop_id = ?1 AND dismissed = 0 LIMIT 1",
            params![desktop_id as i64],
            decode_notification_row,
        )
        .optional()
        .map_err(db_err)
    }

    pub fn get_notification(
        &self,
        device_id: &str,
        notification_id: &str,
    ) -> Result<Option<NotificationRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.query_row(
            "SELECT notification_id, device_id, app_name, package_name, title,
                    body_preview, desktop_id, dismissed, privacy_redacted, posted_at, updated_at
             FROM notifications WHERE device_id = ?1 AND notification_id = ?2",
            params![device_id, notification_id],
            decode_notification_row,
        )
        .optional()
        .map_err(db_err)
    }

    pub fn list_notifications(&self, limit: usize) -> Result<Vec<NotificationRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT notification_id, device_id, app_name, package_name, title,
                        body_preview, desktop_id, dismissed, privacy_redacted, posted_at, updated_at
                 FROM notifications
                 ORDER BY updated_at DESC
                 LIMIT ?1",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map(params![limit as i64], decode_notification_row)
            .map_err(db_err)?;
        collect_rows(rows)
    }

    pub fn expire_notifications(&self, older_than_secs: i64) -> Result<usize, CoreError> {
        let cutoff = Utc::now().timestamp() - older_than_secs;
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let count = conn
            .execute(
                "UPDATE notifications SET dismissed = 1 WHERE dismissed = 0 AND posted_at < ?1",
                params![cutoff],
            )
            .map_err(db_err)?;
        Ok(count)
    }

    pub fn upsert_device_status(
        &self,
        device_id: &str,
        status: &DeviceStatusUpdatePayload,
    ) -> Result<DeviceStatusRecord, CoreError> {
        let now = Utc::now().timestamp();
        let plugins_json = serde_json::to_string(&status.active_plugins)
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO device_status (
                device_id, online, battery_percent, charging, device_model,
                connection_state, last_sync_unix, wifi_connected, wifi_ssid,
                signal_strength_dbm, active_plugins_json, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(device_id) DO UPDATE SET
                online = excluded.online,
                battery_percent = COALESCE(excluded.battery_percent, device_status.battery_percent),
                charging = COALESCE(excluded.charging, device_status.charging),
                device_model = COALESCE(excluded.device_model, device_status.device_model),
                connection_state = excluded.connection_state,
                last_sync_unix = excluded.last_sync_unix,
                wifi_connected = COALESCE(excluded.wifi_connected, device_status.wifi_connected),
                wifi_ssid = COALESCE(excluded.wifi_ssid, device_status.wifi_ssid),
                signal_strength_dbm = COALESCE(excluded.signal_strength_dbm, device_status.signal_strength_dbm),
                active_plugins_json = excluded.active_plugins_json,
                updated_at = excluded.updated_at",
            params![
                device_id,
                if status.online { 1 } else { 0 },
                status.battery_percent.map(|v| v as i64),
                status.charging.map(|v| if v { 1 } else { 0 }),
                status.device_model,
                status.connection_state,
                if status.last_sync_unix > 0 { status.last_sync_unix } else { now },
                status.wifi_connected.map(|v| if v { 1 } else { 0 }),
                status.wifi_ssid,
                status.signal_strength_dbm,
                plugins_json,
                now,
            ],
        )
        .map_err(db_err)?;

        drop(conn);
        Ok(self
            .get_device_status(device_id)?
            .unwrap_or_else(|| DeviceStatusRecord {
                device_id: device_id.to_owned(),
                online: status.online,
                battery_percent: status.battery_percent,
                charging: status.charging,
                device_model: status.device_model.clone(),
                connection_state: status.connection_state.clone(),
                last_sync_unix: now,
                wifi_connected: status.wifi_connected,
                wifi_ssid: status.wifi_ssid.clone(),
                signal_strength_dbm: status.signal_strength_dbm,
                active_plugins: status.active_plugins.clone(),
                updated_at: now,
            }))
    }

    pub fn get_device_status(&self, device_id: &str) -> Result<Option<DeviceStatusRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.query_row(
            "SELECT device_id, online, battery_percent, charging, device_model,
                    connection_state, last_sync_unix, wifi_connected, wifi_ssid,
                    signal_strength_dbm, active_plugins_json, updated_at
             FROM device_status WHERE device_id = ?1",
            params![device_id],
            decode_device_status_row,
        )
        .optional()
        .map_err(db_err)
    }

    pub fn list_device_statuses(&self) -> Result<Vec<DeviceStatusRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT device_id, online, battery_percent, charging, device_model,
                        connection_state, last_sync_unix, wifi_connected, wifi_ssid,
                        signal_strength_dbm, active_plugins_json, updated_at
                 FROM device_status
                 ORDER BY updated_at DESC",
            )
            .map_err(db_err)?;
        let rows = stmt
            .query_map([], decode_device_status_row)
            .map_err(db_err)?;
        collect_rows(rows)
    }

    pub fn get_preferences(&self, device_id: &str) -> Result<SyncPreferencesRecord, CoreError> {
        let existing = {
            let conn = self.conn.lock().expect("sync store mutex poisoned");
            conn.query_row(
                "SELECT device_id, clipboard_enabled, clipboard_max_bytes,
                        file_transfer_enabled, download_dir, auto_accept_files,
                        notifications_enabled, notification_show_body, notification_sync_dismiss,
                        blocked_packages_json, device_status_enabled, updated_at
                 FROM sync_preferences WHERE device_id = ?1",
                params![device_id],
                decode_prefs_row,
            )
            .optional()
            .map_err(db_err)?
        };
        if let Some(prefs) = existing {
            return Ok(prefs);
        }

        // Fall back to global preferences if asking for a specific device.
        if device_id != GLOBAL_PREFS_DEVICE_ID {
            let global = self.get_preferences(GLOBAL_PREFS_DEVICE_ID)?;
            return Ok(SyncPreferencesRecord {
                device_id: device_id.to_owned(),
                ..global
            });
        }

        let def = SyncPreferencesRecord::default_for(GLOBAL_PREFS_DEVICE_ID, &self.default_download_dir);
        self.save_preferences(&def)?;
        Ok(def)
    }

    pub fn save_preferences(&self, prefs: &SyncPreferencesRecord) -> Result<(), CoreError> {
        let now = Utc::now().timestamp();
        let blocked_json = serde_json::to_string(&prefs.blocked_packages)
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO sync_preferences (
                device_id, clipboard_enabled, clipboard_max_bytes,
                file_transfer_enabled, download_dir, auto_accept_files,
                notifications_enabled, notification_show_body, notification_sync_dismiss,
                blocked_packages_json, device_status_enabled, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(device_id) DO UPDATE SET
                clipboard_enabled = excluded.clipboard_enabled,
                clipboard_max_bytes = excluded.clipboard_max_bytes,
                file_transfer_enabled = excluded.file_transfer_enabled,
                download_dir = excluded.download_dir,
                auto_accept_files = excluded.auto_accept_files,
                notifications_enabled = excluded.notifications_enabled,
                notification_show_body = excluded.notification_show_body,
                notification_sync_dismiss = excluded.notification_sync_dismiss,
                blocked_packages_json = excluded.blocked_packages_json,
                device_status_enabled = excluded.device_status_enabled,
                updated_at = excluded.updated_at",
            params![
                prefs.device_id,
                if prefs.clipboard_enabled { 1 } else { 0 },
                prefs.clipboard_max_bytes as i64,
                if prefs.file_transfer_enabled { 1 } else { 0 },
                prefs.download_dir,
                if prefs.auto_accept_files { 1 } else { 0 },
                if prefs.notifications_enabled { 1 } else { 0 },
                if prefs.notification_show_body { 1 } else { 0 },
                if prefs.notification_sync_dismiss { 1 } else { 0 },
                blocked_json,
                if prefs.device_status_enabled { 1 } else { 0 },
                now,
            ],
        )
        .map_err(db_err)?;
        Ok(())
    }
}

fn db_err(err: rusqlite::Error) -> CoreError {
    CoreError::Database(err.to_string())
}

fn collect_rows<T, F>(rows: rusqlite::MappedRows<'_, F>) -> Result<Vec<T>, CoreError>
where
    F: FnMut(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
{
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(db_err)?);
    }
    Ok(out)
}

fn decode_transfer_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TransferRecord> {
    let fsize: i64 = r.get(5)?;
    let bytes_tx: i64 = r.get(6)?;
    let verified: i64 = r.get(9)?;
    Ok(TransferRecord {
        transfer_id: r.get(0)?,
        device_id: r.get(1)?,
        direction: r.get(2)?,
        file_name: r.get(3)?,
        local_path: r.get(4)?,
        file_size: fsize.max(0) as u64,
        bytes_transferred: bytes_tx.max(0) as u64,
        expected_sha256: r.get(7)?,
        actual_sha256: r.get(8)?,
        verified: verified != 0,
        state: r.get(10)?,
        batch_id: r.get(11)?,
        error: r.get(12)?,
        created_at: r.get(13)?,
        updated_at: r.get(14)?,
    })
}

fn decode_notification_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<NotificationRecord> {
    let desktop_id: Option<i64> = r.get(6)?;
    let dismissed: i64 = r.get(7)?;
    let redacted: i64 = r.get(8)?;
    Ok(NotificationRecord {
        notification_id: r.get(0)?,
        device_id: r.get(1)?,
        app_name: r.get(2)?,
        package_name: r.get(3)?,
        title: r.get(4)?,
        body_preview: r.get(5)?,
        desktop_id: desktop_id.and_then(|v| u32::try_from(v).ok()),
        dismissed: dismissed != 0,
        privacy_redacted: redacted != 0,
        posted_at: r.get(9)?,
        updated_at: r.get(10)?,
    })
}

fn decode_device_status_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<DeviceStatusRecord> {
    let online: i64 = r.get(1)?;
    let batt: Option<i64> = r.get(2)?;
    let charging: Option<i64> = r.get(3)?;
    let wifi: Option<i64> = r.get(7)?;
    let plugins_json: String = r.get(10)?;
    Ok(DeviceStatusRecord {
        device_id: r.get(0)?,
        online: online != 0,
        battery_percent: batt.and_then(|v| u8::try_from(v).ok()),
        charging: charging.map(|v| v != 0),
        device_model: r.get(4)?,
        connection_state: r.get(5)?,
        last_sync_unix: r.get(6)?,
        wifi_connected: wifi.map(|v| v != 0),
        wifi_ssid: r.get(8)?,
        signal_strength_dbm: r.get(9)?,
        active_plugins: serde_json::from_str(&plugins_json).unwrap_or_default(),
        updated_at: r.get(11)?,
    })
}

fn decode_prefs_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<SyncPreferencesRecord> {
    let clip_en: i64 = r.get(1)?;
    let clip_max: i64 = r.get(2)?;
    let ft_en: i64 = r.get(3)?;
    let auto_acc: i64 = r.get(5)?;
    let notif_en: i64 = r.get(6)?;
    let show_body: i64 = r.get(7)?;
    let sync_dis: i64 = r.get(8)?;
    let blocked_json: String = r.get(9)?;
    let dev_en: i64 = r.get(10)?;
    Ok(SyncPreferencesRecord {
        device_id: r.get(0)?,
        clipboard_enabled: clip_en != 0,
        clipboard_max_bytes: clip_max.clamp(256, 32 * 1024) as u32,
        file_transfer_enabled: ft_en != 0,
        download_dir: r.get(4)?,
        auto_accept_files: auto_acc != 0,
        notifications_enabled: notif_en != 0,
        notification_show_body: show_body != 0,
        notification_sync_dismiss: sync_dis != 0,
        blocked_packages: serde_json::from_str(&blocked_json).unwrap_or_default(),
        device_status_enabled: dev_en != 0,
        updated_at: r.get(11)?,
    })
}

impl SyncStore {
    pub fn record_shared_url(&self, rec: &SharedUrlRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT INTO shared_urls (event_id, device_id, direction, url, title, opened, timestamp_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(event_id) DO UPDATE SET opened = excluded.opened",
            params![
                rec.event_id,
                rec.device_id,
                rec.direction,
                rec.url,
                rec.title,
                if rec.opened { 1 } else { 0 },
                rec.timestamp_unix
            ],
        )
        .map_err(|e| CoreError::Database(format!("failed to save shared url: {e}")))?;
        Ok(())
    }

    pub fn list_shared_urls(&self, limit: usize) -> Result<Vec<SharedUrlRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT event_id, device_id, direction, url, title, opened, timestamp_unix
                 FROM shared_urls ORDER BY timestamp_unix DESC LIMIT ?1",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                let opened: i64 = r.get(5)?;
                Ok(SharedUrlRecord {
                    event_id: r.get(0)?,
                    device_id: r.get(1)?,
                    direction: r.get(2)?,
                    url: r.get(3)?,
                    title: r.get(4)?,
                    opened: opened != 0,
                    timestamp_unix: r.get(6)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Database(e.to_string()))
    }

    pub fn record_telephony_event(&self, rec: &TelephonyEventRecord) -> Result<(), CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        conn.execute(
            "INSERT OR IGNORE INTO telephony_events (event_id, device_id, kind, title, body, privacy_redacted, timestamp_unix)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                rec.event_id,
                rec.device_id,
                rec.kind,
                rec.title,
                rec.body,
                if rec.privacy_redacted { 1 } else { 0 },
                rec.timestamp_unix
            ],
        )
        .map_err(|e| CoreError::Database(format!("failed to save telephony event: {e}")))?;
        Ok(())
    }

    pub fn list_telephony_events(&self, limit: usize) -> Result<Vec<TelephonyEventRecord>, CoreError> {
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT event_id, device_id, kind, title, body, privacy_redacted, timestamp_unix
                 FROM telephony_events ORDER BY timestamp_unix DESC LIMIT ?1",
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.max(1) as i64], |r| {
                let redacted: i64 = r.get(5)?;
                Ok(TelephonyEventRecord {
                    event_id: r.get(0)?,
                    device_id: r.get(1)?,
                    kind: r.get(2)?,
                    title: r.get(3)?,
                    body: r.get(4)?,
                    privacy_redacted: redacted != 0,
                    timestamp_unix: r.get(6)?,
                })
            })
            .map_err(|e| CoreError::Database(e.to_string()))?;
        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|e| CoreError::Database(e.to_string()))
    }

    /// Prune expired synchronization events older than `max_age_secs` (never endlessly replaying stale data).
    pub fn prune_expired_events(&self, max_age_secs: i64) -> Result<usize, CoreError> {
        let cutoff = Utc::now().timestamp() - max_age_secs.max(60);
        let conn = self.conn.lock().expect("sync store mutex poisoned");
        let mut total = 0usize;
        total += conn
            .execute("DELETE FROM sync_events WHERE created_at < ?1", params![cutoff])
            .map_err(|e| CoreError::Database(e.to_string()))?;
        total += conn
            .execute(
                "DELETE FROM clipboard_events WHERE timestamp_unix < ?1",
                params![cutoff],
            )
            .map_err(|e| CoreError::Database(e.to_string()))?;
        Ok(total)
    }
}
