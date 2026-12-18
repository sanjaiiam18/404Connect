use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::error::ProtocolError;

/// Current 404 Connect wire protocol version.
pub const PROTOCOL_VERSION: u32 = 1;

/// Maximum permitted size (in bytes) for a single JSON control packet.
pub const MAX_PACKET_BYTES: usize = 64 * 1024;

/// Maximum permitted clock skew (in seconds) for incoming packet timestamps.
pub const MAX_CLOCK_SKEW_SECS: i64 = 300;

/// Supported control packet types.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PacketType {
    #[serde(rename = "device.identity")]
    DeviceIdentity,
    #[serde(rename = "device.discovered")]
    DeviceDiscovered,
    #[serde(rename = "device.pair.request")]
    DevicePairRequest,
    #[serde(rename = "device.pair.accept")]
    DevicePairAccept,
    #[serde(rename = "device.pair.reject")]
    DevicePairReject,
    #[serde(rename = "device.heartbeat")]
    DeviceHeartbeat,
    #[serde(rename = "device.status")]
    DeviceStatus,
    #[serde(rename = "device.status.update")]
    DeviceStatusUpdate,
    #[serde(rename = "device.status.request")]
    DeviceStatusRequest,
    #[serde(rename = "device.status.response")]
    DeviceStatusResponse,
    #[serde(rename = "device.disconnect")]
    DeviceDisconnect,
    #[serde(rename = "clipboard.update")]
    ClipboardUpdate,
    #[serde(rename = "clipboard.ack")]
    ClipboardAck,
    #[serde(rename = "clipboard.sync.request")]
    ClipboardSyncRequest,
    #[serde(rename = "notification.created")]
    NotificationCreated,
    #[serde(rename = "notification.dismiss")]
    NotificationDismiss,
    #[serde(rename = "notification.ack")]
    NotificationAck,
    #[serde(rename = "file.transfer.request")]
    FileTransferRequest,
    #[serde(rename = "file.transfer.accept")]
    FileTransferAccept,
    #[serde(rename = "file.transfer.reject")]
    FileTransferReject,
    #[serde(rename = "file.transfer.chunk")]
    FileTransferChunk,
    #[serde(rename = "file.transfer.progress")]
    FileTransferProgress,
    #[serde(rename = "file.transfer.complete")]
    FileTransferComplete,
    #[serde(rename = "file.transfer.cancel")]
    FileTransferCancel,
    #[serde(rename = "sync.event.ack")]
    SyncEventAck,
    #[serde(rename = "sync.event.error")]
    SyncEventError,
    #[serde(rename = "media.metadata")]
    MediaMetadata,
    #[serde(rename = "media.control")]
    MediaControl,
    #[serde(rename = "media.request")]
    MediaRequest,
    #[serde(rename = "browser.url.share")]
    BrowserUrlShare,
    #[serde(rename = "telephony.call.event")]
    TelephonyCallEvent,
    #[serde(rename = "telephony.sms.event")]
    TelephonySmsEvent,
    #[serde(rename = "stream.start")]
    StreamStart,
    #[serde(rename = "stream.stop")]
    StreamStop,
    #[serde(rename = "stream.status")]
    StreamStatus,
    #[serde(rename = "remote.input.request")]
    RemoteInputRequest,
    #[serde(rename = "remote.input.consent")]
    RemoteInputConsent,
    #[serde(rename = "remote.input.event")]
    RemoteInputEvent,
    #[serde(rename = "remote.input.stop")]
    RemoteInputStop,
}

impl PacketType {
    /// Returns true if this packet type is allowed before a peer is trusted/paired.
    pub fn allowed_unpaired(&self) -> bool {
        matches!(
            self,
            Self::DeviceIdentity
                | Self::DevicePairRequest
                | Self::DevicePairAccept
                | Self::DevicePairReject
                | Self::DeviceDisconnect
        )
    }

    /// Returns true if this packet type represents a synchronization event managed by the SyncEngine.
    pub fn is_sync_event(&self) -> bool {
        matches!(
            self,
            Self::ClipboardUpdate
                | Self::ClipboardAck
                | Self::ClipboardSyncRequest
                | Self::FileTransferRequest
                | Self::FileTransferAccept
                | Self::FileTransferReject
                | Self::FileTransferChunk
                | Self::FileTransferProgress
                | Self::FileTransferComplete
                | Self::FileTransferCancel
                | Self::NotificationCreated
                | Self::NotificationDismiss
                | Self::NotificationAck
                | Self::DeviceStatus
                | Self::DeviceStatusUpdate
                | Self::DeviceStatusRequest
                | Self::DeviceStatusResponse
                | Self::SyncEventAck
                | Self::SyncEventError
                | Self::MediaMetadata
                | Self::MediaControl
                | Self::MediaRequest
                | Self::BrowserUrlShare
                | Self::TelephonyCallEvent
                | Self::TelephonySmsEvent
                | Self::StreamStart
                | Self::StreamStop
                | Self::StreamStatus
                | Self::RemoteInputRequest
                | Self::RemoteInputConsent
                | Self::RemoteInputEvent
                | Self::RemoteInputStop
        )
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::DeviceIdentity => "device.identity",
            Self::DeviceDiscovered => "device.discovered",
            Self::DevicePairRequest => "device.pair.request",
            Self::DevicePairAccept => "device.pair.accept",
            Self::DevicePairReject => "device.pair.reject",
            Self::DeviceHeartbeat => "device.heartbeat",
            Self::DeviceStatus => "device.status",
            Self::DeviceStatusUpdate => "device.status.update",
            Self::DeviceStatusRequest => "device.status.request",
            Self::DeviceStatusResponse => "device.status.response",
            Self::DeviceDisconnect => "device.disconnect",
            Self::ClipboardUpdate => "clipboard.update",
            Self::ClipboardAck => "clipboard.ack",
            Self::ClipboardSyncRequest => "clipboard.sync.request",
            Self::NotificationCreated => "notification.created",
            Self::NotificationDismiss => "notification.dismiss",
            Self::NotificationAck => "notification.ack",
            Self::FileTransferRequest => "file.transfer.request",
            Self::FileTransferAccept => "file.transfer.accept",
            Self::FileTransferReject => "file.transfer.reject",
            Self::FileTransferChunk => "file.transfer.chunk",
            Self::FileTransferProgress => "file.transfer.progress",
            Self::FileTransferComplete => "file.transfer.complete",
            Self::FileTransferCancel => "file.transfer.cancel",
            Self::SyncEventAck => "sync.event.ack",
            Self::SyncEventError => "sync.event.error",
            Self::MediaMetadata => "media.metadata",
            Self::MediaControl => "media.control",
            Self::MediaRequest => "media.request",
            Self::BrowserUrlShare => "browser.url.share",
            Self::TelephonyCallEvent => "telephony.call.event",
            Self::TelephonySmsEvent => "telephony.sms.event",
            Self::StreamStart => "stream.start",
            Self::StreamStop => "stream.stop",
            Self::StreamStatus => "stream.status",
            Self::RemoteInputRequest => "remote.input.request",
            Self::RemoteInputConsent => "remote.input.consent",
            Self::RemoteInputEvent => "remote.input.event",
            Self::RemoteInputStop => "remote.input.stop",
        }
    }
}

/// Versioned JSON packet envelope used across all 404 Connect control channels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Packet {
    pub version: u32,
    pub message_id: String,
    #[serde(rename = "type")]
    pub packet_type: PacketType,
    pub timestamp: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub destination_device_id: Option<String>,
    pub payload: Value,
}

impl Packet {
    /// Construct a new packet using the current protocol version and UTC timestamp.
    pub fn new<T: Serialize>(
        packet_type: PacketType,
        payload: &T,
    ) -> Result<Self, ProtocolError> {
        let payload_val =
            serde_json::to_value(payload).map_err(|e| ProtocolError::JsonError(e.to_string()))?;
        if !payload_val.is_object() {
            return Err(ProtocolError::InvalidPayload(
                "packet payload must serialize to a JSON object".into(),
            ));
        }
        Ok(Self {
            version: PROTOCOL_VERSION,
            message_id: Uuid::new_v4().to_string(),
            packet_type,
            timestamp: Utc::now().timestamp(),
            event_id: None,
            source_device_id: None,
            destination_device_id: None,
            payload: payload_val,
        })
    }

    /// Construct a new synchronization event packet with explicit event ID, source, and destination.
    pub fn new_sync<T: Serialize>(
        packet_type: PacketType,
        source_device_id: impl Into<String>,
        destination_device_id: impl Into<String>,
        payload: &T,
    ) -> Result<Self, ProtocolError> {
        let payload_val =
            serde_json::to_value(payload).map_err(|e| ProtocolError::JsonError(e.to_string()))?;
        if !payload_val.is_object() {
            return Err(ProtocolError::InvalidPayload(
                "packet payload must serialize to a JSON object".into(),
            ));
        }
        let id = Uuid::new_v4().to_string();
        let pkt = Self {
            version: PROTOCOL_VERSION,
            message_id: id.clone(),
            packet_type,
            timestamp: Utc::now().timestamp(),
            event_id: Some(id),
            source_device_id: Some(source_device_id.into()),
            destination_device_id: Some(destination_device_id.into()),
            payload: payload_val,
        };
        pkt.validate()?;
        Ok(pkt)
    }

    /// Return the effective event ID (`event_id` if present, otherwise `message_id`).
    pub fn effective_event_id(&self) -> &str {
        self.event_id.as_deref().unwrap_or(&self.message_id)
    }

    /// Parse and validate a raw UTF-8 JSON byte slice against the current UTC clock.
    pub fn from_bytes_validated(bytes: &[u8]) -> Result<Self, ProtocolError> {
        Self::from_bytes_validated_at(bytes, Utc::now().timestamp())
    }

    /// Parse and validate a raw UTF-8 JSON byte slice against a given reference timestamp.
    pub fn from_bytes_validated_at(bytes: &[u8], now_ts: i64) -> Result<Self, ProtocolError> {
        if bytes.is_empty() {
            return Err(ProtocolError::EmptyPacket);
        }
        if bytes.len() > MAX_PACKET_BYTES {
            return Err(ProtocolError::PacketTooLarge {
                max: MAX_PACKET_BYTES,
                actual: bytes.len(),
            });
        }

        // First parse loosely to return clear structured errors for version/type/payload.
        let raw_val: Value =
            serde_json::from_slice(bytes).map_err(|e| ProtocolError::JsonError(e.to_string()))?;
        let obj = raw_val
            .as_object()
            .ok_or_else(|| ProtocolError::JsonError("root value must be a JSON object".into()))?;

        let version = obj
            .get("version")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| ProtocolError::InvalidPayload("missing or invalid version".into()))?;
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion {
                expected: PROTOCOL_VERSION,
                actual: version,
            });
        }

        let type_str = obj
            .get("type")
            .and_then(|v| v.as_str())
            .ok_or_else(|| ProtocolError::InvalidMessageType("<missing>".into()))?;
        let packet_type: PacketType =
            serde_json::from_value(Value::String(type_str.to_owned()))
                .map_err(|_| ProtocolError::InvalidMessageType(type_str.to_owned()))?;

        let packet: Packet = serde_json::from_value(raw_val)
            .map_err(|e| ProtocolError::JsonError(e.to_string()))?;
        packet.validate_at(now_ts)?;
        let _ = packet_type;
        Ok(packet)
    }

    /// Validate an already constructed packet against the current UTC clock.
    pub fn validate(&self) -> Result<(), ProtocolError> {
        self.validate_at(Utc::now().timestamp())
    }

    /// Validate packet fields against a supplied reference timestamp (Unix seconds).
    pub fn validate_at(&self, now_ts: i64) -> Result<(), ProtocolError> {
        if self.version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion {
                expected: PROTOCOL_VERSION,
                actual: self.version,
            });
        }

        if !is_valid_id(&self.message_id) {
            return Err(ProtocolError::InvalidMessageId(self.message_id.clone()));
        }
        if let Some(eid) = &self.event_id {
            if !is_valid_id(eid) {
                return Err(ProtocolError::InvalidMessageId(eid.clone()));
            }
        }
        if let Some(src) = &self.source_device_id {
            if !is_valid_id(src) {
                return Err(ProtocolError::InvalidPayload(
                    "invalid source_device_id".into(),
                ));
            }
        }
        if let Some(dst) = &self.destination_device_id {
            if !is_valid_id(dst) {
                return Err(ProtocolError::InvalidPayload(
                    "invalid destination_device_id".into(),
                ));
            }
        }

        if (now_ts - self.timestamp).abs() > MAX_CLOCK_SKEW_SECS {
            return Err(ProtocolError::TimestampOutOfRange {
                timestamp: self.timestamp,
                now: now_ts,
            });
        }

        if !self.payload.is_object() {
            return Err(ProtocolError::InvalidPayload(
                "payload must be a JSON object".into(),
            ));
        }

        // Guard against embedding raw binary file blobs inside control JSON packets.
        if let Some(map) = self.payload.as_object() {
            for forbidden in ["file_bytes", "binary_data", "raw_bytes", "blob"] {
                if map.contains_key(forbidden) {
                    return Err(ProtocolError::InvalidPayload(format!(
                        "binary field '{forbidden}' is forbidden in JSON control packets"
                    )));
                }
            }
        }

        Ok(())
    }

    /// Serialize the packet to JSON bytes while enforcing `MAX_PACKET_BYTES`.
    pub fn to_bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        let bytes =
            serde_json::to_vec(self).map_err(|e| ProtocolError::JsonError(e.to_string()))?;
        if bytes.len() > MAX_PACKET_BYTES {
            return Err(ProtocolError::PacketTooLarge {
                max: MAX_PACKET_BYTES,
                actual: bytes.len(),
            });
        }
        Ok(bytes)
    }

    /// Deserialize the payload into a strongly-typed struct.
    pub fn parse_payload<T: for<'de> Deserialize<'de>>(&self) -> Result<T, ProtocolError> {
        serde_json::from_value(self.payload.clone())
            .map_err(|e| ProtocolError::InvalidPayload(e.to_string()))
    }
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
