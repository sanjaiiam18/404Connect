use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{ring as rustls_ring, verify_tls12_signature, verify_tls13_signature, WebPkiSupportedAlgorithms};
use rustls::server::danger::{ClientCertVerified, ClientCertVerifier};
use rustls::{
    ClientConfig, DigitallySignedStruct, DistinguishedName, Error as RustlsError,
    SignatureScheme, ServerConfig,
};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};
use x509_parser::prelude::*;

use crate::error::SecurityError;
use crate::identity::{sha256_hex, DeviceIdentity};

#[allow(deprecated)]
fn ring_crypto_provider() -> rustls::crypto::CryptoProvider {
    rustls_ring::default_provider()
}

/// Custom mutual-TLS verifier for peer-to-peer self-signed device certificates.
///
/// Cryptographic TLS handshake signatures are strictly verified, while trust-level
/// authorization (paired vs. pairing-only vs. revoked) is enforced at the session
/// layer immediately after handshake using the peer certificate's SHA-256 fingerprint
/// and optionally a pinned expected fingerprint.
#[derive(Debug)]
struct PeerCertificateVerifier {
    supported_algs: WebPkiSupportedAlgorithms,
    expected_fingerprint: Option<String>,
}

impl PeerCertificateVerifier {
    fn new(expected_fingerprint: Option<String>) -> Self {
        Self {
            supported_algs: ring_crypto_provider().signature_verification_algorithms,
            expected_fingerprint,
        }
    }

    fn check_cert(&self, end_entity: &CertificateDer<'_>, now: UnixTime) -> Result<(), RustlsError> {
        let (_, cert) = parse_x509_certificate(end_entity.as_ref())
            .map_err(|_| RustlsError::InvalidCertificate(rustls::CertificateError::BadEncoding))?;

        let now_secs = now.as_secs() as i64;
        if now_secs < cert.validity().not_before.timestamp() {
            return Err(RustlsError::InvalidCertificate(
                rustls::CertificateError::NotValidYet,
            ));
        }
        if now_secs > cert.validity().not_after.timestamp() {
            return Err(RustlsError::InvalidCertificate(
                rustls::CertificateError::Expired,
            ));
        }

        if let Some(expected) = &self.expected_fingerprint {
            let actual = sha256_hex(end_entity.as_ref());
            if &actual != expected {
                return Err(RustlsError::InvalidCertificate(
                    rustls::CertificateError::ApplicationVerificationFailure,
                ));
            }
        }

        Ok(())
    }
}

impl ServerCertVerifier for PeerCertificateVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        now: UnixTime,
    ) -> Result<ServerCertVerified, RustlsError> {
        self.check_cert(end_entity, now)?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(message, cert, dss, &self.supported_algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(message, cert, dss, &self.supported_algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported_algs.supported_schemes()
    }
}

impl ClientCertVerifier for PeerCertificateVerifier {
    fn offer_client_auth(&self) -> bool {
        true
    }

    fn client_auth_mandatory(&self) -> bool {
        true
    }

    fn root_hint_subjects(&self) -> &[DistinguishedName] {
        &[]
    }

    fn verify_client_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        now: UnixTime,
    ) -> Result<ClientCertVerified, RustlsError> {
        self.check_cert(end_entity, now)?;
        Ok(ClientCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls12_signature(message, cert, dss, &self.supported_algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, RustlsError> {
        verify_tls13_signature(message, cert, dss, &self.supported_algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported_algs.supported_schemes()
    }
}

/// Build a mutual-TLS 1.3 `ServerConfig` requiring client certificates.
pub fn build_server_config(identity: &DeviceIdentity) -> Result<Arc<ServerConfig>, SecurityError> {
    let verifier = Arc::new(PeerCertificateVerifier::new(None));
    let provider = Arc::new(ring_crypto_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| SecurityError::Tls(format!("TLS protocol version error: {e}")))?
        .with_client_cert_verifier(verifier)
        .with_single_cert(vec![identity.cert_der()], identity.private_key_der())
        .map_err(|e| SecurityError::Tls(format!("server cert setup failed: {e}")))?;
    Ok(Arc::new(config))
}

/// Build a mutual-TLS 1.3 `ClientConfig` presenting this device's certificate.
///
/// If `expected_fingerprint` is `Some`, the TLS handshake immediately aborts if the
/// server's leaf certificate does not match that SHA-256 fingerprint.
pub fn build_client_config(
    identity: &DeviceIdentity,
    expected_fingerprint: Option<String>,
) -> Result<Arc<ClientConfig>, SecurityError> {
    let verifier = Arc::new(PeerCertificateVerifier::new(expected_fingerprint));
    let provider = Arc::new(ring_crypto_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|e| SecurityError::Tls(format!("TLS protocol version error: {e}")))?
        .dangerous()
        .with_custom_certificate_verifier(verifier)
        .with_client_auth_cert(vec![identity.cert_der()], identity.private_key_der())
        .map_err(|e| SecurityError::Tls(format!("client cert setup failed: {e}")))?;
    Ok(Arc::new(config))
}
