use thiserror::Error;

/// Structured errors returned by the 404 Connect core engine.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("protocol error: {0}")]
    Protocol(#[from] connect_protocol::ProtocolError),

    #[error("security error: {0}")]
    Security(#[from] connect_security::SecurityError),

    #[error("discovery error: {0}")]
    Discovery(#[from] connect_discovery::DiscoveryError),

    #[error("network I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("device not found: {0}")]
    DeviceNotFound(String),

    #[error("plugin not found: {0}")]
    PluginNotFound(String),

    #[error("pairing failed: {0}")]
    PairingFailed(String),

    #[error("connection rejected: {0}")]
    ConnectionRejected(String),

    #[error("operation timed out: {0}")]
    Timeout(String),

    #[error("database error: {0}")]
    Database(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("permission denied: {0}")]
    PermissionDenied(String),
}
