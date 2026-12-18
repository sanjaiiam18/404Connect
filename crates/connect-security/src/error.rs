use thiserror::Error;

/// Security, identity, TLS, pairing, and trust-store errors.
#[derive(Debug, Error)]
pub enum SecurityError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("XDG directory resolution failed: {0}")]
    XdgResolution(String),

    #[error("cryptographic operation failed: {0}")]
    Crypto(String),

    #[error("certificate error: {0}")]
    Certificate(String),

    #[error("TLS configuration or verification error: {0}")]
    Tls(String),

    #[error("pairing error: {0}")]
    Pairing(String),

    #[error("trust database error: {0}")]
    Database(String),

    #[error("serialization error: {0}")]
    Serialization(String),
}
