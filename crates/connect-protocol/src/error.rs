use thiserror::Error;

/// Errors produced during packet parsing, serialization, or validation.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ProtocolError {
    #[error("packet exceeds maximum allowed size of {max} bytes (got {actual} bytes)")]
    PacketTooLarge { max: usize, actual: usize },

    #[error("empty packet frame")]
    EmptyPacket,

    #[error("unsupported protocol version: {actual} (expected {expected})")]
    UnsupportedVersion { expected: u32, actual: u32 },

    #[error("invalid message_id: {0}")]
    InvalidMessageId(String),

    #[error("unknown or invalid message type: {0}")]
    InvalidMessageType(String),

    #[error("timestamp {timestamp} outside allowed skew window relative to {now}")]
    TimestampOutOfRange { timestamp: i64, now: i64 },

    #[error("invalid payload: {0}")]
    InvalidPayload(String),

    #[error("malformed JSON packet: {0}")]
    JsonError(String),

    #[error("invalid binary stream header: {0}")]
    InvalidBinaryHeader(String),
}
