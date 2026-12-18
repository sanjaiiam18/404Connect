use std::fs;
use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use connect_protocol::DeviceType;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::SecurityError;

/// Result of verifying a peer certificate against the persistent SQLite trust store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustStatus {
    /// Device is paired, active, and its presented certificate fingerprint matches.
    Trusted,
    /// Device was explicitly unpaired/revoked and must not reconnect as trusted.
    Revoked,
    /// Device ID is known as paired, but its certificate fingerprint changed (possible MITM/clone).
    FingerprintMismatch,
    /// Device has not been paired yet.
    Unknown,
}

/// Persisted trust record for a paired or revoked remote device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedDeviceRecord {
    pub device_id: String,
    pub device_name: String,
    pub device_type: DeviceType,
    pub cert_fingerprint: String,
    pub paired_at: i64,
    pub last_seen: i64,
    pub revoked: bool,
    pub revoked_at: Option<i64>,
    pub capabilities: Vec<String>,
}

/// SQLite-backed store for paired device certificates and revocation state.
pub struct TrustStore {
    conn: Mutex<Connection>,
}

impl TrustStore {
    /// Open (or initialize) the SQLite trust store at `db_path`.
    pub fn open(db_path: impl AsRef<Path>) -> Result<Self, SecurityError> {
        let path = db_path.as_ref();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| SecurityError::Io {
                path: parent.display().to_string(),
                source: e,
            })?;
        }

        let conn = Connection::open(path)
            .map_err(|e| SecurityError::Database(format!("failed to open trust.db: {e}")))?;

        #[cfg(unix)]
        if path.exists() {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
        }

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS trusted_devices (
                 device_id TEXT PRIMARY KEY,
                 device_name TEXT NOT NULL,
                 device_type TEXT NOT NULL,
                 cert_fingerprint TEXT NOT NULL,
                 paired_at INTEGER NOT NULL,
                 last_seen INTEGER NOT NULL,
                 revoked INTEGER NOT NULL DEFAULT 0,
                 revoked_at INTEGER,
                 capabilities_json TEXT NOT NULL DEFAULT '[]'
             );",
        )
        .map_err(|e| SecurityError::Database(format!("failed to initialize schema: {e}")))?;

        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    /// Persist a newly paired device (clearing any prior revocation only on explicit new pairing).
    pub fn record_paired(
        &self,
        device_id: &str,
        device_name: &str,
        device_type: DeviceType,
        cert_fingerprint: &str,
        capabilities: &[String],
    ) -> Result<(), SecurityError> {
        let now = Utc::now().timestamp();
        let caps_json = serde_json::to_string(capabilities)
            .map_err(|e| SecurityError::Serialization(e.to_string()))?;
        let type_str = device_type.to_string();

        let conn = self.conn.lock().expect("trust store mutex poisoned");
        conn.execute(
            "INSERT INTO trusted_devices (
                 device_id, device_name, device_type, cert_fingerprint,
                 paired_at, last_seen, revoked, revoked_at, capabilities_json
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?5, 0, NULL, ?6)
             ON CONFLICT(device_id) DO UPDATE SET
                 device_name = excluded.device_name,
                 device_type = excluded.device_type,
                 cert_fingerprint = excluded.cert_fingerprint,
                 paired_at = excluded.paired_at,
                 last_seen = excluded.last_seen,
                 revoked = 0,
                 revoked_at = NULL,
                 capabilities_json = excluded.capabilities_json",
            params![
                device_id,
                device_name,
                type_str,
                cert_fingerprint,
                now,
                caps_json
            ],
        )
        .map_err(|e| SecurityError::Database(format!("failed to save paired device: {e}")))?;

        Ok(())
    }

    /// Check whether `(device_id, cert_fingerprint)` is trusted, revoked, mismatched, or unknown.
    pub fn check_trust(&self, device_id: &str, cert_fingerprint: &str) -> Result<TrustStatus, SecurityError> {
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        let row: Option<(String, i64)> = conn
            .query_row(
                "SELECT cert_fingerprint, revoked FROM trusted_devices WHERE device_id = ?1",
                params![device_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| SecurityError::Database(format!("trust query failed: {e}")))?;

        match row {
            None => Ok(TrustStatus::Unknown),
            Some((_, revoked)) if revoked != 0 => Ok(TrustStatus::Revoked),
            Some((stored_fp, _)) if stored_fp == cert_fingerprint => Ok(TrustStatus::Trusted),
            Some(_) => Ok(TrustStatus::FingerprintMismatch),
        }
    }

    /// Rename a trusted device persistently in SQLite.
    pub fn rename_device(&self, device_id: &str, new_name: &str) -> Result<bool, SecurityError> {
        let trimmed = new_name.trim();
        if trimmed.is_empty() || trimmed.len() > 64 {
            return Err(SecurityError::Database(
                "device name must be 1..=64 characters".into(),
            ));
        }
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        let updated = conn
            .execute(
                "UPDATE trusted_devices SET device_name = ?1 WHERE device_id = ?2 AND revoked = 0",
                params![trimmed, device_id],
            )
            .map_err(|e| SecurityError::Database(format!("failed to rename device: {e}")))?;
        Ok(updated > 0)
    }

    /// Update `last_seen` timestamp for an active trusted device.
    pub fn touch_last_seen(&self, device_id: &str) -> Result<(), SecurityError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        conn.execute(
            "UPDATE trusted_devices SET last_seen = ?1 WHERE device_id = ?2 AND revoked = 0",
            params![now, device_id],
        )
        .map_err(|e| SecurityError::Database(format!("failed to update last_seen: {e}")))?;
        Ok(())
    }

    /// Revoke trust for a device so it cannot reconnect as trusted.
    pub fn revoke(&self, device_id: &str) -> Result<bool, SecurityError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        let updated = conn
            .execute(
                "UPDATE trusted_devices SET revoked = 1, revoked_at = ?1 WHERE device_id = ?2",
                params![now, device_id],
            )
            .map_err(|e| SecurityError::Database(format!("failed to revoke device: {e}")))?;
        Ok(updated > 0)
    }

    /// List all currently trusted (non-revoked) devices.
    pub fn list_trusted(&self) -> Result<Vec<TrustedDeviceRecord>, SecurityError> {
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        let mut stmt = conn
            .prepare(
                "SELECT device_id, device_name, device_type, cert_fingerprint,
                        paired_at, last_seen, revoked, revoked_at, capabilities_json
                 FROM trusted_devices
                 WHERE revoked = 0
                 ORDER BY paired_at ASC",
            )
            .map_err(|e| SecurityError::Database(format!("prepare list_trusted failed: {e}")))?;

        let rows = stmt
            .query_map([], |r| {
                let type_str: String = r.get(2)?;
                let caps_json: String = r.get(8)?;
                let revoked_int: i64 = r.get(6)?;
                Ok(TrustedDeviceRecord {
                    device_id: r.get(0)?,
                    device_name: r.get(1)?,
                    device_type: parse_device_type(&type_str),
                    cert_fingerprint: r.get(3)?,
                    paired_at: r.get(4)?,
                    last_seen: r.get(5)?,
                    revoked: revoked_int != 0,
                    revoked_at: r.get(7)?,
                    capabilities: serde_json::from_str(&caps_json).unwrap_or_default(),
                })
            })
            .map_err(|e| SecurityError::Database(format!("query_map failed: {e}")))?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| SecurityError::Database(format!("row decode failed: {e}")))?);
        }
        Ok(out)
    }

    pub fn get_record(&self, device_id: &str) -> Result<Option<TrustedDeviceRecord>, SecurityError> {
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        conn.query_row(
            "SELECT device_id, device_name, device_type, cert_fingerprint,
                    paired_at, last_seen, revoked, revoked_at, capabilities_json
             FROM trusted_devices WHERE device_id = ?1",
            params![device_id],
            decode_trust_row,
        )
        .optional()
        .map_err(|e| SecurityError::Database(format!("get_record failed: {e}")))
    }

    pub fn find_trusted_by_fingerprint(
        &self,
        cert_fingerprint: &str,
    ) -> Result<Option<TrustedDeviceRecord>, SecurityError> {
        let conn = self.conn.lock().expect("trust store mutex poisoned");
        conn.query_row(
            "SELECT device_id, device_name, device_type, cert_fingerprint,
                    paired_at, last_seen, revoked, revoked_at, capabilities_json
             FROM trusted_devices WHERE cert_fingerprint = ?1 AND revoked = 0 LIMIT 1",
            params![cert_fingerprint],
            decode_trust_row,
        )
        .optional()
        .map_err(|e| SecurityError::Database(format!("find_trusted_by_fingerprint failed: {e}")))
    }
}

fn decode_trust_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<TrustedDeviceRecord> {
    let type_str: String = r.get(2)?;
    let caps_json: String = r.get(8)?;
    let revoked_int: i64 = r.get(6)?;
    Ok(TrustedDeviceRecord {
        device_id: r.get(0)?,
        device_name: r.get(1)?,
        device_type: parse_device_type(&type_str),
        cert_fingerprint: r.get(3)?,
        paired_at: r.get(4)?,
        last_seen: r.get(5)?,
        revoked: revoked_int != 0,
        revoked_at: r.get(7)?,
        capabilities: serde_json::from_str(&caps_json).unwrap_or_default(),
    })
}

fn parse_device_type(s: &str) -> DeviceType {
    match s {
        "desktop" => DeviceType::Desktop,
        "laptop" => DeviceType::Laptop,
        "phone" => DeviceType::Phone,
        "tablet" => DeviceType::Tablet,
        _ => DeviceType::Unknown,
    }
}
