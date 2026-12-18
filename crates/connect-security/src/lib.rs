pub mod error;
pub mod identity;
pub mod pairing;
pub mod tls;
pub mod trust_store;
pub mod xdg;

pub use error::SecurityError;
pub use identity::{sha256_hex, verify_cert_signature, DeviceIdentity, IdentityMetadata};
pub use pairing::{
    compute_verification_code, generate_challenge, pairing_transcript, PairingChallengeStore,
    PairingQrPayload, PendingPairing, PAIRING_CHALLENGE_TTL_SECS,
};
pub use tls::{build_client_config, build_server_config};
pub use trust_store::{TrustStatus, TrustStore, TrustedDeviceRecord};
pub use xdg::XdgPaths;

#[cfg(test)]
mod tests {
    use super::*;
    use connect_protocol::DeviceType;
    use tempfile::TempDir;

    #[test]
    fn identity_generation_persists_and_redacts_debug() {
        let dir = TempDir::new().unwrap();
        let paths = XdgPaths::from_root(dir.path());
        let id1 = DeviceIdentity::load_or_create(&paths, Some("404-laptop"), DeviceType::Laptop)
            .expect("creates identity");
        let id2 = DeviceIdentity::load_or_create(&paths, None, DeviceType::Laptop)
            .expect("reloads identity");

        assert_eq!(id1.device_id(), id2.device_id());
        assert_eq!(id1.cert_fingerprint(), id2.cert_fingerprint());
        assert_eq!(id1.device_name(), "404-laptop");

        let debug_str = format!("{id1:?}");
        assert!(debug_str.contains("<redacted>"));
        assert!(!debug_str.contains("BEGIN PRIVATE KEY"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(paths.key_path()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn signature_and_qr_pairing_verification() {
        let id_a = DeviceIdentity::generate("node-a".into(), DeviceType::Desktop).unwrap();
        let id_b = DeviceIdentity::generate("node-b".into(), DeviceType::Laptop).unwrap();

        let store = PairingChallengeStore::new();
        let (challenge, expires_at) = store.issue_challenge(120).unwrap();

        let qr = PairingQrPayload {
            version: 1,
            device_id: id_a.device_id().into(),
            device_name: id_a.device_name().into(),
            cert_fingerprint: id_a.cert_fingerprint().into(),
            challenge: challenge.clone(),
            addrs: vec!["127.0.0.1:17160".into()],
            expires_at,
        };
        let uri = qr.to_uri().unwrap();
        let parsed = PairingQrPayload::from_uri(&uri).unwrap();
        assert_eq!(parsed, qr);

        let sas_a = compute_verification_code(
            id_a.cert_fingerprint(),
            id_b.cert_fingerprint(),
            &challenge,
        );
        let sas_b = compute_verification_code(
            id_b.cert_fingerprint(),
            id_a.cert_fingerprint(),
            &challenge,
        );
        assert_eq!(sas_a, sas_b);
        assert_eq!(sas_a.len(), 6);

        let transcript = pairing_transcript(
            id_b.device_id(),
            id_b.cert_fingerprint(),
            id_a.device_id(),
            id_a.cert_fingerprint(),
            &challenge,
        );
        let sig = id_b.sign(&transcript).unwrap();
        verify_cert_signature(id_b.cert_der().as_ref(), &transcript, &sig)
            .expect("signature verifies against peer X.509 cert");
        assert!(verify_cert_signature(id_a.cert_der().as_ref(), &transcript, &sig).is_err());

        store.consume_issued_challenge(&challenge).unwrap();
        assert!(store.consume_issued_challenge(&challenge).is_err());
    }

    #[test]
    fn trust_store_persistence_and_revocation() {
        let dir = TempDir::new().unwrap();
        let db_path = dir.path().join("trust.db");
        let fp = "a".repeat(64);

        {
            let store = TrustStore::open(&db_path).unwrap();
            assert_eq!(store.check_trust("dev-1", &fp).unwrap(), TrustStatus::Unknown);

            store
                .record_paired("dev-1", "Phone", DeviceType::Phone, &fp, &["clipboard".into()])
                .unwrap();
            assert_eq!(store.check_trust("dev-1", &fp).unwrap(), TrustStatus::Trusted);
            assert_eq!(
                store.check_trust("dev-1", &"b".repeat(64)).unwrap(),
                TrustStatus::FingerprintMismatch
            );
        }

        // Reopen DB to verify persistence across restarts, then revoke.
        {
            let store = TrustStore::open(&db_path).unwrap();
            assert_eq!(store.list_trusted().unwrap().len(), 1);
            assert!(store.revoke("dev-1").unwrap());
            assert_eq!(store.check_trust("dev-1", &fp).unwrap(), TrustStatus::Revoked);
            assert_eq!(store.list_trusted().unwrap().len(), 0);
        }
    }
}
