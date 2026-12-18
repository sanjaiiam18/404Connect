use std::collections::HashMap;
use std::sync::Mutex;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::error::SecurityError;

/// Default lifetime (in seconds) of a QR or interactive pairing challenge.
pub const PAIRING_CHALLENGE_TTL_SECS: i64 = 120;

/// Payload encoded into a 404 Connect pairing QR code (`404connect://pair?data=...`).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PairingQrPayload {
    pub version: u32,
    pub device_id: String,
    pub device_name: String,
    pub cert_fingerprint: String,
    pub challenge: String,
    pub addrs: Vec<String>,
    pub expires_at: i64,
}

impl PairingQrPayload {
    pub fn to_uri(&self) -> Result<String, SecurityError> {
        let json =
            serde_json::to_vec(self).map_err(|e| SecurityError::Serialization(e.to_string()))?;
        let encoded = URL_SAFE_NO_PAD.encode(json);
        Ok(format!("404connect://pair?data={encoded}"))
    }

    pub fn from_uri(uri: &str) -> Result<Self, SecurityError> {
        let encoded = uri
            .strip_prefix("404connect://pair?data=")
            .ok_or_else(|| SecurityError::Pairing("invalid pairing QR URI prefix".into()))?;
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|e| SecurityError::Pairing(format!("invalid base64url QR payload: {e}")))?;
        let payload: Self = serde_json::from_slice(&bytes)
            .map_err(|e| SecurityError::Pairing(format!("invalid JSON QR payload: {e}")))?;
        if payload.version != 1 {
            return Err(SecurityError::Pairing(format!(
                "unsupported QR payload version {}",
                payload.version
            )));
        }
        if payload.cert_fingerprint.len() != 64 {
            return Err(SecurityError::Pairing(
                "QR payload has invalid cert_fingerprint".into(),
            ));
        }
        if Utc::now().timestamp() > payload.expires_at {
            return Err(SecurityError::Pairing("QR pairing challenge expired".into()));
        }
        Ok(payload)
    }
}

/// Generate a cryptographically random 32-byte challenge nonce encoded as base64url.
pub fn generate_challenge() -> Result<String, SecurityError> {
    let rng = SystemRandom::new();
    let mut buf = [0u8; 32];
    rng.fill(&mut buf)
        .map_err(|_| SecurityError::Crypto("CSPRNG failure generating pairing challenge".into()))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// Compute a symmetric 6-digit human verification code (Short Authentication String)
/// bound to both peers' certificate fingerprints and the pairing challenge nonce.
pub fn compute_verification_code(fp_a: &str, fp_b: &str, challenge: &str) -> String {
    let (first, second) = if fp_a <= fp_b {
        (fp_a, fp_b)
    } else {
        (fp_b, fp_a)
    };
    let material = format!("404CONNECT-SAS-V1|{first}|{second}|{challenge}");
    let hash = digest(&SHA256, material.as_bytes());
    let bytes = hash.as_ref();
    let num = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000;
    format!("{num:06}")
}

/// Canonical transcript bytes signed by each device during pairing.
pub fn pairing_transcript(
    initiator_id: &str,
    initiator_fp: &str,
    responder_id: &str,
    responder_fp: &str,
    challenge: &str,
) -> Vec<u8> {
    format!("404CONNECT-PAIR-V1|{initiator_id}|{initiator_fp}|{responder_id}|{responder_fp}|{challenge}")
        .into_bytes()
}

/// Pending pairing state awaiting explicit user confirmation.
#[derive(Debug, Clone)]
pub struct PendingPairing {
    pub peer_device_id: String,
    pub peer_device_name: String,
    pub peer_fingerprint: String,
    pub challenge: String,
    pub verification_code: String,
    pub expires_at: i64,
    pub is_outgoing: bool,
}

#[derive(Debug, Clone)]
struct IssuedChallenge {
    expires_at: i64,
}

/// Thread-safe store managing short-lived QR challenges and pending user approvals.
#[derive(Debug, Default)]
pub struct PairingChallengeStore {
    issued: Mutex<HashMap<String, IssuedChallenge>>,
    pending: Mutex<HashMap<String, PendingPairing>>,
}

impl PairingChallengeStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Issue a new single-use short-lived challenge nonce for QR pairing.
    pub fn issue_challenge(&self, ttl_secs: i64) -> Result<(String, i64), SecurityError> {
        let challenge = generate_challenge()?;
        let expires_at = Utc::now().timestamp() + ttl_secs.max(10);
        let mut guard = self.issued.lock().expect("issued mutex poisoned");
        Self::prune_issued(&mut guard);
        guard.insert(challenge.clone(), IssuedChallenge { expires_at });
        Ok((challenge, expires_at))
    }

    /// Consume and validate a previously issued QR challenge (single-use, unexpired).
    pub fn consume_issued_challenge(&self, challenge: &str) -> Result<(), SecurityError> {
        let now = Utc::now().timestamp();
        let mut guard = self.issued.lock().expect("issued mutex poisoned");
        Self::prune_issued(&mut guard);
        let entry = guard
            .remove(challenge)
            .ok_or_else(|| SecurityError::Pairing("unknown or already used challenge".into()))?;
        if now > entry.expires_at {
            return Err(SecurityError::Pairing("pairing challenge expired".into()));
        }
        Ok(())
    }

    pub fn insert_pending(&self, entry: PendingPairing) {
        let mut guard = self.pending.lock().expect("pending mutex poisoned");
        Self::prune_pending(&mut guard);
        guard.insert(entry.peer_device_id.clone(), entry);
    }

    pub fn get_pending(&self, peer_device_id: &str) -> Option<PendingPairing> {
        let mut guard = self.pending.lock().expect("pending mutex poisoned");
        Self::prune_pending(&mut guard);
        guard.get(peer_device_id).cloned()
    }

    pub fn take_pending(&self, peer_device_id: &str) -> Option<PendingPairing> {
        let mut guard = self.pending.lock().expect("pending mutex poisoned");
        Self::prune_pending(&mut guard);
        guard.remove(peer_device_id)
    }

    fn prune_issued(map: &mut HashMap<String, IssuedChallenge>) {
        let now = Utc::now().timestamp();
        map.retain(|_, v| v.expires_at >= now);
    }

    fn prune_pending(map: &mut HashMap<String, PendingPairing>) {
        let now = Utc::now().timestamp();
        map.retain(|_, v| v.expires_at >= now);
    }
}
