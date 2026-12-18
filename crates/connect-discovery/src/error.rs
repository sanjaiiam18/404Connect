use thiserror::Error;

/// Errors emitted by UDP or mDNS device discovery.
#[derive(Debug, Error)]
pub enum DiscoveryError {
    #[error("network I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("mDNS error: {0}")]
    Mdns(String),

    #[error("protocol error: {0}")]
    Protocol(#[from] connect_protocol::ProtocolError),
}
