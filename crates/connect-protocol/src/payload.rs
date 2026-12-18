use serde::{Deserialize, Serialize};
use std::fmt;

use crate::error::ProtocolError;

/// Device form-factor reported in discovery and identity packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceType {
    Desktop,
    Laptop,
    Phone,
    Tablet,
    Unknown,
}

impl fmt::Display for DeviceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Desktop => "desktop",
            Self::Laptop => "laptop",
            Self::Phone => "phone",
            Self::Tablet => "tablet",
            Self::Unknown => "unknown",
        };
        f.write_str(s)
    }
}

/// Identity payload exchanged over UDP discovery and immediately after mTLS handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityPayload {
    pub device_id: String,
    pub device_name: String,
    pub device_type: DeviceType,
    pub protocol_version: u32,
    pub tcp_port: u16,
    pub cert_fingerprint: String,
    #[serde(default)]
    pub capabilities: Vec<String>,
}

impl IdentityPayload {
    /// Validate required identity fields.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.device_id.trim().is_empty() || self.device_id.len() > 128 {
            return Err(ProtocolError::InvalidPayload(
                "device_id must be 1..=128 characters".into(),
            ));
        }
        if self.device_name.trim().is_empty() || self.device_name.len() > 128 {
            return Err(ProtocolError::InvalidPayload(
                "device_name must be 1..=128 characters".into(),
            ));
        }
        if self.tcp_port == 0 {
            return Err(ProtocolError::InvalidPayload(
                "tcp_port must be non-zero".into(),
            ));
        }
        if self.cert_fingerprint.len() != 64
            || !self.cert_fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(ProtocolError::InvalidPayload(
                "cert_fingerprint must be a 64-char hex SHA-256 digest".into(),
            ));
        }
        if self.capabilities.len() > 64 {
            return Err(ProtocolError::InvalidPayload(
                "too many declared capabilities".into(),
            ));
        }
        Ok(())
    }
}

/// Pairing initiation payload sent over an authenticated (but untrusted) TLS channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRequestPayload {
    pub device_id: String,
    pub device_name: String,
    pub cert_fingerprint: String,
    /// Short-lived base64url challenge nonce (either from QR or generated for interactive pairing).
    pub challenge: String,
    /// 6-digit or 8-char human verification code derived from both fingerprints and challenge.
    pub verification_code: String,
    /// Base64 signature over the pairing transcript using the sender's private key.
    pub signature: String,
    /// Unix timestamp (seconds) when the challenge expires.
    pub expires_at: i64,
}

impl PairRequestPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.device_id.trim().is_empty() || self.device_name.trim().is_empty() {
            return Err(ProtocolError::InvalidPayload(
                "pair request requires non-empty device_id and device_name".into(),
            ));
        }
        if self.cert_fingerprint.len() != 64
            || !self.cert_fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(ProtocolError::InvalidPayload(
                "pair request requires 64-char hex cert_fingerprint".into(),
            ));
        }
        if self.challenge.is_empty() || self.challenge.len() > 256 {
            return Err(ProtocolError::InvalidPayload(
                "pair request challenge must be 1..=256 characters".into(),
            ));
        }
        if self.verification_code.trim().is_empty() || self.verification_code.len() > 32 {
            return Err(ProtocolError::InvalidPayload(
                "pair request verification_code invalid".into(),
            ));
        }
        if self.signature.is_empty() || self.signature.len() > 512 {
            return Err(ProtocolError::InvalidPayload(
                "pair request signature invalid".into(),
            ));
        }
        Ok(())
    }
}

/// Pairing approval response signed by the accepting peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairAcceptPayload {
    pub device_id: String,
    pub cert_fingerprint: String,
    pub challenge: String,
    pub verification_code: String,
    pub signature: String,
}

impl PairAcceptPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.device_id.trim().is_empty()
            || self.challenge.is_empty()
            || self.verification_code.trim().is_empty()
            || self.signature.is_empty()
        {
            return Err(ProtocolError::InvalidPayload(
                "pair accept missing required fields".into(),
            ));
        }
        if self.cert_fingerprint.len() != 64
            || !self.cert_fingerprint.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(ProtocolError::InvalidPayload(
                "pair accept requires 64-char hex cert_fingerprint".into(),
            ));
        }
        Ok(())
    }
}

/// Pairing rejection payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairRejectPayload {
    pub device_id: String,
    pub reason: String,
}

/// Heartbeat keepalive payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeartbeatPayload {
    pub sequence: u64,
}

/// Device status update payload (Phase 1/2 legacy + Phase 3 fields).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceStatusPayload {
    pub online: bool,
    #[serde(default)]
    pub active_plugins: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_level: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_charging: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_strength: Option<i32>,
}

/// Phase 3 device status telemetry update / response payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceStatusUpdatePayload {
    pub online: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub battery_percent: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charging: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_model: Option<String>,
    #[serde(default = "default_connection_state")]
    pub connection_state: String,
    #[serde(default)]
    pub last_sync_unix: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_connected: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wifi_ssid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_strength_dbm: Option<i32>,
    #[serde(default)]
    pub active_plugins: Vec<String>,
}

fn default_connection_state() -> String {
    "connected".to_owned()
}

impl DeviceStatusUpdatePayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if let Some(pct) = self.battery_percent {
            if pct > 100 {
                return Err(ProtocolError::InvalidPayload(
                    "battery_percent must be 0..=100".into(),
                ));
            }
        }
        if let Some(model) = &self.device_model {
            if model.len() > 128 {
                return Err(ProtocolError::InvalidPayload(
                    "device_model exceeds 128 chars".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Request peer device status telemetry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceStatusRequestPayload {
    pub request_id: String,
}

/// Graceful disconnect notification payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisconnectPayload {
    pub reason: String,
}

/// Maximum clipboard text byte length permitted inside a single control packet.
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 32 * 1024;

/// Universal clipboard update payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardUpdatePayload {
    pub event_id: String,
    #[serde(default = "default_mime_text")]
    pub content_type: String,
    pub text: String,
    pub content_hash: String,
    pub byte_len: usize,
    #[serde(default)]
    pub sensitive: bool,
    #[serde(default = "default_clipboard_origin")]
    pub source_origin: String,
}

fn default_mime_text() -> String {
    "text/plain".to_owned()
}

fn default_clipboard_origin() -> String {
    "user".to_owned()
}

impl ClipboardUpdatePayload {
    pub fn validate(&self, max_bytes: usize) -> Result<(), ProtocolError> {
        if self.event_id.trim().is_empty() || self.event_id.len() > 128 {
            return Err(ProtocolError::InvalidPayload("invalid clipboard event_id".into()));
        }
        if self.content_type != "text/plain" {
            return Err(ProtocolError::InvalidPayload(
                "only text/plain clipboard payloads are supported".into(),
            ));
        }
        if self.sensitive {
            return Err(ProtocolError::InvalidPayload(
                "sensitive clipboard payloads must not be transmitted".into(),
            ));
        }
        let actual_len = self.text.len();
        if actual_len > max_bytes.min(MAX_CLIPBOARD_TEXT_BYTES) {
            return Err(ProtocolError::InvalidPayload(format!(
                "clipboard text exceeds limit ({actual_len} > {max_bytes})"
            )));
        }
        if self.content_hash.len() != 64
            || !self.content_hash.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return Err(ProtocolError::InvalidPayload(
                "clipboard content_hash must be 64-char hex SHA-256".into(),
            ));
        }
        Ok(())
    }
}

/// Acknowledgement for a processed clipboard update.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardAckPayload {
    pub event_id: String,
    pub content_hash: String,
    pub applied: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Request latest permitted clipboard state on reconnect or user trigger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipboardSyncRequestPayload {
    pub event_id: String,
    pub reason: String,
}

/// Metadata-only file transfer request (binary bytes travel on dedicated TCP stream).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferRequestPayload {
    pub transfer_id: String,
    pub file_name: String,
    pub file_size: u64,
    pub sha256: String,
    pub stream_port: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chunk_size: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction_mode: Option<String>,
}

impl FileTransferRequestPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.transfer_id.trim().is_empty() || self.transfer_id.len() > 128 {
            return Err(ProtocolError::InvalidPayload("invalid transfer_id".into()));
        }
        if !is_safe_filename(&self.file_name) {
            return Err(ProtocolError::InvalidPayload(format!(
                "unsafe file_name '{}'",
                self.file_name
            )));
        }
        if self.sha256.len() != 64 || !self.sha256.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ProtocolError::InvalidPayload(
                "file transfer requires 64-char hex sha256".into(),
            ));
        }
        Ok(())
    }
}

/// Safe filename check: single path component, no traversal, no NUL/control characters.
pub fn is_safe_filename(name: &str) -> bool {
    if name.is_empty() || name.len() > 255 || name == "." || name == ".." {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return false;
    }
    !name.chars().any(|c| c.is_control())
}

/// File transfer acceptance with optional byte offset for resume.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferAcceptPayload {
    pub transfer_id: String,
    pub stream_port: u16,
    #[serde(default)]
    pub resume_offset: u64,
    #[serde(default = "default_chunk_size")]
    pub chunk_size: u32,
}

fn default_chunk_size() -> u32 {
    65536
}

/// File transfer rejection payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferRejectPayload {
    pub transfer_id: String,
    pub reason: String,
}

/// Metadata-only chunk checkpoint notification (binary payload travels on `404B` stream).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferChunkPayload {
    pub transfer_id: String,
    pub chunk_index: u64,
    pub offset: u64,
    pub chunk_bytes: u32,
    pub chunk_sha256: String,
}

/// Progress update for a binary transfer stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferProgressPayload {
    pub transfer_id: String,
    pub bytes_transferred: u64,
    pub total_bytes: u64,
    pub completed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
}

/// Final completion + SHA-256 verification status for a file transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferCompletePayload {
    pub transfer_id: String,
    pub sha256: String,
    pub bytes_transferred: u64,
    pub verified: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Cancel or pause an active file transfer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileTransferCancelPayload {
    pub transfer_id: String,
    pub reason: String,
    #[serde(default)]
    pub pause_only: bool,
}

/// Notification mirroring payload (Android -> 404OS).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationCreatedPayload {
    pub notification_id: String,
    pub app_name: String,
    pub package_name: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    pub posted_at: i64,
    #[serde(default = "default_true")]
    pub dismissible: bool,
    #[serde(default)]
    pub is_sensitive: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_base64: Option<String>,
    #[serde(default)]
    pub privacy_redacted: bool,
}

fn default_true() -> bool {
    true
}

impl NotificationCreatedPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.notification_id.trim().is_empty() || self.notification_id.len() > 256 {
            return Err(ProtocolError::InvalidPayload("invalid notification_id".into()));
        }
        if self.package_name.trim().is_empty() || self.package_name.len() > 256 {
            return Err(ProtocolError::InvalidPayload("invalid package_name".into()));
        }
        if self.app_name.len() > 128 || self.title.len() > 512 {
            return Err(ProtocolError::InvalidPayload(
                "notification app_name or title exceeds limit".into(),
            ));
        }
        if let Some(body) = &self.body {
            if body.len() > 4096 {
                return Err(ProtocolError::InvalidPayload(
                    "notification body exceeds 4096 bytes".into(),
                ));
            }
        }
        if let Some(icon) = &self.icon_base64 {
            if icon.len() > 24 * 1024 {
                return Err(ProtocolError::InvalidPayload(
                    "notification icon_base64 exceeds 24 KiB".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Notification dismissal synchronization payload (bidirectional).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationDismissPayload {
    pub notification_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_name: Option<String>,
    pub dismissed_by_device_id: String,
    #[serde(default)]
    pub reason: String,
}

/// Notification processing acknowledgement payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotificationAckPayload {
    pub notification_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub desktop_notification_id: Option<u32>,
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Synchronization engine event acknowledgement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEventAckPayload {
    pub event_id: String,
    pub event_type: String,
    pub status: String,
}

/// Synchronization engine error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncEventErrorPayload {
    pub event_id: String,
    pub event_type: String,
    pub code: String,
    pub message: String,
}

/// Active media session metadata & supported operations reported by Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaMetadataPayload {
    pub supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artist: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub album: Option<String>,
    #[serde(default = "default_playback_state")]
    pub playback_state: String,
    #[serde(default)]
    pub position_ms: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub can_play: bool,
    #[serde(default)]
    pub can_pause: bool,
    #[serde(default)]
    pub can_next: bool,
    #[serde(default)]
    pub can_previous: bool,
    #[serde(default)]
    pub can_adjust_volume: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume_percent: Option<u8>,
}

fn default_playback_state() -> String {
    "stopped".to_owned()
}

impl Default for MediaMetadataPayload {
    fn default() -> Self {
        Self {
            supported: false,
            player_name: None,
            title: None,
            artist: None,
            album: None,
            playback_state: default_playback_state(),
            position_ms: 0,
            duration_ms: 0,
            can_play: false,
            can_pause: false,
            can_next: false,
            can_previous: false,
            can_adjust_volume: false,
            volume_percent: None,
        }
    }
}

impl MediaMetadataPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !matches!(
            self.playback_state.as_str(),
            "playing" | "paused" | "stopped"
        ) {
            return Err(ProtocolError::InvalidPayload(format!(
                "invalid media playback_state '{}'",
                self.playback_state
            )));
        }
        if let Some(vol) = self.volume_percent {
            if vol > 100 {
                return Err(ProtocolError::InvalidPayload(
                    "volume_percent must be 0..=100".into(),
                ));
            }
        }
        for s in [&self.player_name, &self.title, &self.artist, &self.album]
            .into_iter()
            .flatten()
        {
            if s.len() > 512 {
                return Err(ProtocolError::InvalidPayload(
                    "media metadata field exceeds 512 bytes".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Media playback command sent from 404OS MPRIS2 adapter to Android.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaControlPayload {
    pub action: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<u8>,
}

impl MediaControlPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !matches!(
            self.action.as_str(),
            "play" | "pause" | "play_pause" | "next" | "previous" | "stop" | "volume_up" | "volume_down" | "volume_set"
        ) {
            return Err(ProtocolError::InvalidPayload(format!(
                "unsupported media control action '{}'",
                self.action
            )));
        }
        if let Some(v) = self.value {
            if v > 100 {
                return Err(ProtocolError::InvalidPayload(
                    "volume value must be 0..=100".into(),
                ));
            }
        }
        Ok(())
    }
}

/// Request current media session metadata from paired peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaRequestPayload {
    pub request_id: String,
}

/// Browser URL sharing payload (only HTTP/HTTPS URLs are accepted; opening always requires user confirmation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserUrlSharePayload {
    pub event_id: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default = "default_true")]
    pub require_confirmation: bool,
}

impl BrowserUrlSharePayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.event_id.trim().is_empty() || self.event_id.len() > 128 {
            return Err(ProtocolError::InvalidPayload("invalid url share event_id".into()));
        }
        let trimmed = self.url.trim();
        if trimmed.is_empty() || trimmed.len() > 2048 {
            return Err(ProtocolError::InvalidPayload("url must be 1..=2048 bytes".into()));
        }
        let lower = trimmed.to_ascii_lowercase();
        if !(lower.starts_with("http://") || lower.starts_with("https://")) {
            return Err(ProtocolError::InvalidPayload(
                "only http:// and https:// URLs may be shared".into(),
            ));
        }
        if trimmed.chars().any(|c| c.is_control()) {
            return Err(ProtocolError::InvalidPayload("url contains control characters".into()));
        }
        Ok(())
    }
}

/// Call event notification forwarded by Android (read-only desktop presentation).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelephonyCallEventPayload {
    pub event_id: String,
    pub state: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caller_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    #[serde(default)]
    pub privacy_redacted: bool,
    pub timestamp_unix: i64,
}

impl TelephonyCallEventPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !matches!(self.state.as_str(), "ringing" | "offhook" | "idle" | "missed") {
            return Err(ProtocolError::InvalidPayload("invalid call state".into()));
        }
        if self.event_id.trim().is_empty() || self.event_id.len() > 128 {
            return Err(ProtocolError::InvalidPayload("invalid call event_id".into()));
        }
        Ok(())
    }
}

/// SMS notification event forwarded by Android (subject to permissions and privacy filtering).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TelephonySmsEventPayload {
    pub event_id: String,
    pub sender: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phone_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_preview: Option<String>,
    #[serde(default)]
    pub privacy_redacted: bool,
    pub timestamp_unix: i64,
}

impl TelephonySmsEventPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if self.event_id.trim().is_empty() || self.sender.trim().is_empty() {
            return Err(ProtocolError::InvalidPayload("invalid sms event".into()));
        }
        if self.body_preview.as_deref().map_or(0, str::len) > 512 {
            return Err(ProtocolError::InvalidPayload("sms body_preview exceeds 512 bytes".into()));
        }
        Ok(())
    }
}

/// Camera / screen mirror stream start or negotiation request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamControlPayload {
    pub stream_id: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera_facing: Option<String>,
    #[serde(default = "default_stream_width")]
    pub width: u16,
    #[serde(default = "default_stream_height")]
    pub height: u16,
    #[serde(default = "default_stream_fps")]
    pub fps: u8,
    #[serde(default = "default_stream_quality")]
    pub quality: u8,
    #[serde(default = "default_stream_codec")]
    pub codec: String,
}

fn default_stream_width() -> u16 { 1280 }
fn default_stream_height() -> u16 { 720 }
fn default_stream_fps() -> u8 { 24 }
fn default_stream_quality() -> u8 { 75 }
fn default_stream_codec() -> String { "mjpeg".to_owned() }

impl StreamControlPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !matches!(self.kind.as_str(), "camera" | "screen") {
            return Err(ProtocolError::InvalidPayload("stream kind must be camera or screen".into()));
        }
        if self.width < 160 || self.width > 3840 || self.height < 120 || self.height > 2160 {
            return Err(ProtocolError::InvalidPayload("stream dimensions out of bounds".into()));
        }
        if self.fps == 0 || self.fps > 60 {
            return Err(ProtocolError::InvalidPayload("stream fps must be 1..=60".into()));
        }
        if self.quality < 10 || self.quality > 100 {
            return Err(ProtocolError::InvalidPayload("stream quality must be 10..=100".into()));
        }
        Ok(())
    }
}

/// Active status or stop notification for a camera/screen stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamStatusPayload {
    pub stream_id: String,
    pub kind: String,
    pub active: bool,
    #[serde(default)]
    pub width: u16,
    #[serde(default)]
    pub height: u16,
    #[serde(default)]
    pub fps: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Request explicit user consent on Android for an authorized remote-input session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteInputRequestPayload {
    pub session_id: String,
    pub ttl_secs: u64,
    pub reason: String,
}

/// Consent decision sent from Android for remote input.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteInputConsentPayload {
    pub session_id: String,
    pub granted: bool,
    pub expires_at_unix: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Authorized remote input action event (only processed while session is actively consented).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteInputEventPayload {
    pub session_id: String,
    pub kind: String,
    #[serde(default)]
    pub x_norm: f32,
    #[serde(default)]
    pub y_norm: f32,
    #[serde(default)]
    pub dx: f32,
    #[serde(default)]
    pub dy: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_code: Option<String>,
}

impl RemoteInputEventPayload {
    pub fn validate(&self) -> Result<(), ProtocolError> {
        if !matches!(self.kind.as_str(), "tap" | "swipe" | "text" | "key" | "scroll") {
            return Err(ProtocolError::InvalidPayload("invalid remote input event kind".into()));
        }
        if !(0.0..=1.0).contains(&self.x_norm) || !(0.0..=1.0).contains(&self.y_norm) {
            return Err(ProtocolError::InvalidPayload("normalized coordinates must be 0.0..=1.0".into()));
        }
        if self.text.as_deref().map_or(0, str::len) > 512 {
            return Err(ProtocolError::InvalidPayload("remote input text exceeds 512 bytes".into()));
        }
        Ok(())
    }
}

/// Explicit termination notice for a remote-input session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteInputStopPayload {
    pub session_id: String,
    pub reason: String,
}
