use std::fmt;
use std::fs;
use std::io::Write;
use std::path::Path;

use chrono::{DateTime, Datelike, Duration, Utc};
use connect_protocol::{DeviceType, PROTOCOL_VERSION};
use rcgen::{CertificateParams, DistinguishedName, DnType, KeyPair, SanType, PKCS_ECDSA_P256_SHA256};
use ring::digest::{digest, SHA256};
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, UnparsedPublicKey, ECDSA_P256_SHA256_ASN1, ECDSA_P256_SHA256_ASN1_SIGNING};
use rustls_pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use x509_parser::prelude::*;

use crate::error::SecurityError;
use crate::xdg::XdgPaths;

/// Public device metadata persisted in `identity.json`.
/// Never contains private key material.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IdentityMetadata {
    pub device_id: String,
    pub device_name: String,
    pub device_type: DeviceType,
    pub protocol_version: u32,
    pub cert_fingerprint: String,
    pub created_at: DateTime<Utc>,
}

/// Complete local device identity including X.509 certificate and private keypair.
///
/// `Debug` intentionally omits private key bytes.
pub struct DeviceIdentity {
    pub metadata: IdentityMetadata,
    cert_der: Vec<u8>,
    cert_pem: String,
    key_pkcs8_der: Vec<u8>,
}

impl fmt::Debug for DeviceIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceIdentity")
            .field("device_id", &self.metadata.device_id)
            .field("device_name", &self.metadata.device_name)
            .field("device_type", &self.metadata.device_type)
            .field("protocol_version", &self.metadata.protocol_version)
            .field("cert_fingerprint", &self.metadata.cert_fingerprint)
            .field("key_pkcs8_der", &"<redacted>")
            .finish()
    }
}

impl DeviceIdentity {
    /// Load an existing identity from XDG data directory, or generate and persist a new one.
    pub fn load_or_create(
        paths: &XdgPaths,
        preferred_name: Option<&str>,
        device_type: DeviceType,
    ) -> Result<Self, SecurityError> {
        paths.ensure_dirs()?;

        let meta_path = paths.identity_metadata_path();
        let cert_path = paths.cert_path();
        let key_path = paths.key_path();

        if meta_path.exists() && cert_path.exists() && key_path.exists() {
            let mut identity = Self::load_from_paths(&meta_path, &cert_path, &key_path)?;
            if let Some(name) = preferred_name {
                let trimmed = name.trim();
                if !trimmed.is_empty() && identity.metadata.device_name != trimmed {
                    identity.metadata.device_name = trimmed.to_owned();
                    write_json_atomic(&meta_path, &identity.metadata, 0o644)?;
                }
            }
            return Ok(identity);
        }

        let default_name = preferred_name
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .unwrap_or_else(default_hostname);

        let identity = Self::generate(default_name, device_type)?;
        identity.save_to_paths(&meta_path, &cert_path, &key_path)?;
        Ok(identity)
    }

    /// Generate a fresh UUID v4 device ID, ECDSA P-256 keypair, and self-signed X.509 certificate.
    pub fn generate(device_name: String, device_type: DeviceType) -> Result<Self, SecurityError> {
        let device_id = Uuid::new_v4().to_string();
        let key_pair = KeyPair::generate_for(&PKCS_ECDSA_P256_SHA256)
            .map_err(|e| SecurityError::Crypto(format!("ECDSA keygen failed: {e}")))?;

        let mut params = CertificateParams::default();
        let mut dn = DistinguishedName::new();
        dn.push(DnType::CommonName, &device_id);
        dn.push(DnType::OrganizationName, "404OS Connect");
        params.distinguished_name = dn;

        let uri = format!("urn:404os:device:{device_id}")
            .try_into()
            .map_err(|e| SecurityError::Certificate(format!("invalid SAN URI: {e}")))?;
        params.subject_alt_names = vec![SanType::URI(uri)];

        let now = Utc::now();
        let nb = now - Duration::days(1);
        let na = now + Duration::days(3650);
        params.not_before = rcgen::date_time_ymd(nb.year(), nb.month() as u8, nb.day() as u8);
        params.not_after = rcgen::date_time_ymd(na.year(), na.month() as u8, na.day() as u8);

        let cert = params
            .self_signed(&key_pair)
            .map_err(|e| SecurityError::Certificate(format!("self-sign failed: {e}")))?;

        let cert_der = cert.der().to_vec();
        let cert_pem = cert.pem();
        let key_pkcs8_der = key_pair.serialize_der();

        // Validate that `ring` can load the generated PKCS#8 keypair cleanly.
        let rng = SystemRandom::new();
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key_pkcs8_der, &rng)
            .map_err(|e| SecurityError::Crypto(format!("ring key validation failed: {e}")))?;

        let cert_fingerprint = sha256_hex(&cert_der);

        Ok(Self {
            metadata: IdentityMetadata {
                device_id,
                device_name,
                device_type,
                protocol_version: PROTOCOL_VERSION,
                cert_fingerprint,
                created_at: now,
            },
            cert_der,
            cert_pem,
            key_pkcs8_der,
        })
    }

    fn load_from_paths(
        meta_path: &Path,
        cert_path: &Path,
        key_path: &Path,
    ) -> Result<Self, SecurityError> {
        let meta_bytes = fs::read(meta_path).map_err(|e| SecurityError::Io {
            path: meta_path.display().to_string(),
            source: e,
        })?;
        let metadata: IdentityMetadata = serde_json::from_slice(&meta_bytes)
            .map_err(|e| SecurityError::Serialization(e.to_string()))?;

        let cert_pem = fs::read_to_string(cert_path).map_err(|e| SecurityError::Io {
            path: cert_path.display().to_string(),
            source: e,
        })?;
        let mut cert_reader = std::io::Cursor::new(cert_pem.as_bytes());
        let certs: Vec<CertificateDer<'static>> = rustls_pemfile::certs(&mut cert_reader)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| SecurityError::Certificate(format!("failed to parse cert PEM: {e}")))?;
        let cert_der = certs
            .into_iter()
            .next()
            .ok_or_else(|| SecurityError::Certificate("no certificate found in device.crt".into()))?
            .to_vec();

        let key_pem = fs::read_to_string(key_path).map_err(|e| SecurityError::Io {
            path: key_path.display().to_string(),
            source: e,
        })?;
        let mut key_reader = std::io::Cursor::new(key_pem.as_bytes());
        let private_key = rustls_pemfile::private_key(&mut key_reader)
            .map_err(|e| SecurityError::Crypto(format!("failed to parse key PEM: {e}")))?
            .ok_or_else(|| SecurityError::Crypto("no private key found in device.key".into()))?;

        let key_pkcs8_der = match private_key {
            PrivateKeyDer::Pkcs8(k) => k.secret_pkcs8_der().to_vec(),
            other => {
                return Err(SecurityError::Crypto(format!(
                    "expected PKCS#8 private key, got {other:?}"
                )))
            }
        };

        // Verify keypair loads and matches cert fingerprint.
        let rng = SystemRandom::new();
        EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key_pkcs8_der, &rng)
            .map_err(|e| SecurityError::Crypto(format!("failed to load ECDSA keypair: {e}")))?;

        let computed_fp = sha256_hex(&cert_der);
        if computed_fp != metadata.cert_fingerprint {
            return Err(SecurityError::Certificate(
                "stored cert_fingerprint does not match device.crt".into(),
            ));
        }

        Ok(Self {
            metadata,
            cert_der,
            cert_pem,
            key_pkcs8_der,
        })
    }

    fn save_to_paths(
        &self,
        meta_path: &Path,
        cert_path: &Path,
        key_path: &Path,
    ) -> Result<(), SecurityError> {
        let key_pair = KeyPair::from_der_and_sign_algo(
            &PrivatePkcs8KeyDer::from(self.key_pkcs8_der.as_slice()).into(),
            &PKCS_ECDSA_P256_SHA256,
        )
        .map_err(|e| SecurityError::Crypto(format!("key serialization failed: {e}")))?;
        let key_pem = key_pair.serialize_pem();

        write_bytes_atomic(key_path, key_pem.as_bytes(), 0o600)?;
        write_bytes_atomic(cert_path, self.cert_pem.as_bytes(), 0o644)?;
        write_json_atomic(meta_path, &self.metadata, 0o644)?;
        Ok(())
    }

    pub fn device_id(&self) -> &str {
        &self.metadata.device_id
    }

    pub fn device_name(&self) -> &str {
        &self.metadata.device_name
    }

    pub fn device_type(&self) -> DeviceType {
        self.metadata.device_type
    }

    pub fn cert_fingerprint(&self) -> &str {
        &self.metadata.cert_fingerprint
    }

    pub fn cert_der(&self) -> CertificateDer<'static> {
        CertificateDer::from(self.cert_der.clone())
    }

    pub fn private_key_der(&self) -> PrivateKeyDer<'static> {
        PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(self.key_pkcs8_der.clone()))
    }

    /// Sign arbitrary payload bytes using this device's ECDSA P-256 private key.
    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, SecurityError> {
        let rng = SystemRandom::new();
        let kp = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &self.key_pkcs8_der, &rng)
            .map_err(|e| SecurityError::Crypto(format!("failed to load signing key: {e}")))?;
        let sig = kp
            .sign(&rng, message)
            .map_err(|e| SecurityError::Crypto(format!("ECDSA sign failed: {e}")))?;
        Ok(sig.as_ref().to_vec())
    }
}

/// Compute lowercase hexadecimal SHA-256 digest of a byte slice (used for cert fingerprints).
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(digest(&SHA256, bytes).as_ref())
}

/// Verify an ECDSA P-256 SHA-256 signature against the public key inside an X.509 DER certificate.
pub fn verify_cert_signature(
    cert_der: &[u8],
    message: &[u8],
    signature: &[u8],
) -> Result<(), SecurityError> {
    let (_, cert) = parse_x509_certificate(cert_der)
        .map_err(|e| SecurityError::Certificate(format!("X.509 parse failed: {e}")))?;
    let pubkey_bytes = cert.public_key().subject_public_key.data.as_ref();
    let verifier = UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, pubkey_bytes);
    verifier
        .verify(message, signature)
        .map_err(|_| SecurityError::Crypto("invalid peer ECDSA signature".into()))
}

fn default_hostname() -> String {
    hostname::get()
        .ok()
        .and_then(|s| s.into_string().ok())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "404os-device".to_owned())
}

fn write_json_atomic<T: Serialize>(path: &Path, val: &T, mode: u32) -> Result<(), SecurityError> {
    let bytes =
        serde_json::to_vec_pretty(val).map_err(|e| SecurityError::Serialization(e.to_string()))?;
    write_bytes_atomic(path, &bytes, mode)
}

fn write_bytes_atomic(path: &Path, bytes: &[u8], mode: u32) -> Result<(), SecurityError> {
    let parent = path
        .parent()
        .ok_or_else(|| SecurityError::Io {
            path: path.display().to_string(),
            source: std::io::Error::new(std::io::ErrorKind::InvalidInput, "missing parent dir"),
        })?;
    let tmp_path = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("file"),
        Uuid::new_v4()
    ));

    {
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp_path)
            .map_err(|e| SecurityError::Io {
                path: tmp_path.display().to_string(),
                source: e,
            })?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(mode))
                .map_err(|e| SecurityError::Io {
                    path: tmp_path.display().to_string(),
                    source: e,
                })?;
        }
        f.write_all(bytes).map_err(|e| SecurityError::Io {
            path: tmp_path.display().to_string(),
            source: e,
        })?;
        f.sync_all().map_err(|e| SecurityError::Io {
            path: tmp_path.display().to_string(),
            source: e,
        })?;
    }

    fs::rename(&tmp_path, path).map_err(|e| SecurityError::Io {
        path: path.display().to_string(),
        source: e,
    })?;
    Ok(())
}
