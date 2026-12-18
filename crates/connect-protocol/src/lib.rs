pub mod binary;
pub mod error;
pub mod packet;
pub mod payload;

pub use binary::{
    BinaryStreamHeader, MediaFrameHeader, MediaStreamHeader, BINARY_FLAG_HAS_OFFSET,
    BINARY_FLAG_PULL, BINARY_FLAG_PUSH, BINARY_STREAM_HEADER_LEN, BINARY_STREAM_MAGIC,
    MAX_MEDIA_FRAME_BYTES, MEDIA_FRAME_HEADER_LEN, MEDIA_KIND_CAMERA, MEDIA_KIND_SCREEN,
    MEDIA_STREAM_HEADER_LEN, MEDIA_STREAM_MAGIC,
};
pub use error::ProtocolError;
pub use packet::{Packet, PacketType, MAX_CLOCK_SKEW_SECS, MAX_PACKET_BYTES, PROTOCOL_VERSION};
pub use payload::{
    is_safe_filename, BrowserUrlSharePayload, ClipboardAckPayload, ClipboardSyncRequestPayload,
    ClipboardUpdatePayload, DeviceStatusPayload, DeviceStatusRequestPayload,
    DeviceStatusUpdatePayload, DeviceType, DisconnectPayload, FileTransferAcceptPayload,
    FileTransferCancelPayload, FileTransferChunkPayload, FileTransferCompletePayload,
    FileTransferProgressPayload, FileTransferRejectPayload, FileTransferRequestPayload,
    HeartbeatPayload, IdentityPayload, MediaControlPayload, MediaMetadataPayload,
    MediaRequestPayload, NotificationAckPayload, NotificationCreatedPayload,
    NotificationDismissPayload, PairAcceptPayload, PairRejectPayload, PairRequestPayload,
    RemoteInputConsentPayload, RemoteInputEventPayload, RemoteInputRequestPayload,
    RemoteInputStopPayload, StreamControlPayload, StreamStatusPayload, SyncEventAckPayload,
    SyncEventErrorPayload, TelephonyCallEventPayload, TelephonySmsEventPayload,
    MAX_CLIPBOARD_TEXT_BYTES,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use serde_json::json;

    #[test]
    fn packet_roundtrip_and_validation() {
        let pkt = Packet::new(PacketType::DeviceHeartbeat, &HeartbeatPayload { sequence: 7 })
            .expect("heartbeat packet constructs");
        let bytes = pkt.to_bytes().expect("serializes");
        let parsed = Packet::from_bytes_validated(&bytes).expect("validates");
        assert_eq!(parsed.version, PROTOCOL_VERSION);
        assert_eq!(parsed.packet_type, PacketType::DeviceHeartbeat);
        let hb: HeartbeatPayload = parsed.parse_payload().expect("parses payload");
        assert_eq!(hb.sequence, 7);
    }

    #[test]
    fn rejects_oversized_packet() {
        let oversized = vec![b' '; MAX_PACKET_BYTES + 1];
        let err = Packet::from_bytes_validated(&oversized).unwrap_err();
        assert!(matches!(err, ProtocolError::PacketTooLarge { .. }));
    }

    #[test]
    fn rejects_unsupported_version() {
        let raw = json!({
            "version": 99,
            "message_id": "abc-123",
            "type": "device.heartbeat",
            "timestamp": Utc::now().timestamp(),
            "payload": { "sequence": 1 }
        })
        .to_string();
        let err = Packet::from_bytes_validated(raw.as_bytes()).unwrap_err();
        assert!(matches!(
            err,
            ProtocolError::UnsupportedVersion {
                expected: 1,
                actual: 99
            }
        ));
    }

    #[test]
    fn rejects_unknown_message_type() {
        let raw = json!({
            "version": 1,
            "message_id": "abc-123",
            "type": "shell.exec",
            "timestamp": Utc::now().timestamp(),
            "payload": { "cmd": "whoami" }
        })
        .to_string();
        let err = Packet::from_bytes_validated(raw.as_bytes()).unwrap_err();
        assert!(matches!(err, ProtocolError::InvalidMessageType(_)));
    }

    #[test]
    fn rejects_stale_timestamp() {
        let now = 1_796_200_000;
        let raw = json!({
            "version": 1,
            "message_id": "abc-123",
            "type": "device.heartbeat",
            "timestamp": now - MAX_CLOCK_SKEW_SECS - 10,
            "payload": { "sequence": 1 }
        })
        .to_string();
        let err = Packet::from_bytes_validated_at(raw.as_bytes(), now).unwrap_err();
        assert!(matches!(err, ProtocolError::TimestampOutOfRange { .. }));
    }

    #[test]
    fn rejects_embedded_binary_payload_fields() {
        let now = Utc::now().timestamp();
        let raw = json!({
            "version": 1,
            "message_id": "abc-123",
            "type": "file.transfer.request",
            "timestamp": now,
            "payload": { "file_bytes": "AAAA" }
        })
        .to_string();
        let err = Packet::from_bytes_validated_at(raw.as_bytes(), now).unwrap_err();
        assert!(matches!(err, ProtocolError::InvalidPayload(_)));
    }

    #[test]
    fn binary_header_roundtrip() {
        let hdr = BinaryStreamHeader {
            version: 1,
            flags: 0x0001,
            transfer_id: [42u8; 16],
            payload_len: 1_048_576,
        };
        let encoded = hdr.encode();
        let decoded = BinaryStreamHeader::decode(&encoded).expect("decodes header");
        assert_eq!(decoded, hdr);
    }

    #[test]
    fn phase3_sync_packets_and_validation() {
        let clip = ClipboardUpdatePayload {
            event_id: "evt-1".into(),
            content_type: "text/plain".into(),
            text: "Hello 404OS".into(),
            content_hash: "a".repeat(64),
            byte_len: 11,
            sensitive: false,
            source_origin: "user".into(),
        };
        clip.validate(MAX_CLIPBOARD_TEXT_BYTES).unwrap();
        let pkt = Packet::new_sync(PacketType::ClipboardUpdate, "dev-a", "dev-b", &clip).unwrap();
        assert_eq!(pkt.source_device_id.as_deref(), Some("dev-a"));
        assert_eq!(pkt.destination_device_id.as_deref(), Some("dev-b"));
        assert!(pkt.packet_type.is_sync_event());

        let parsed = Packet::from_bytes_validated(&pkt.to_bytes().unwrap()).unwrap();
        assert_eq!(parsed.event_id, pkt.event_id);

        assert!(is_safe_filename("report.pdf"));
        assert!(!is_safe_filename("../secret"));
        assert!(!is_safe_filename("a/b.txt"));
        assert!(!is_safe_filename("bad\0name"));

        let mut bad_clip = clip.clone();
        bad_clip.sensitive = true;
        assert!(bad_clip.validate(MAX_CLIPBOARD_TEXT_BYTES).is_err());
    }

    #[test]
    fn phase5_streaming_browser_telephony_and_remote_input_validation() {
        let mhdr = MediaStreamHeader {
            version: 1,
            kind: MEDIA_KIND_CAMERA,
            stream_id: [7u8; 16],
        };
        assert_eq!(MediaStreamHeader::decode(&mhdr.encode()).unwrap(), mhdr);

        let fhdr = MediaFrameHeader {
            seq: 42,
            timestamp_ms: 999999,
            width: 1280,
            height: 720,
            payload_len: 16384,
        };
        assert_eq!(MediaFrameHeader::decode(&fhdr.encode()).unwrap(), fhdr);
        let bad_fhdr = MediaFrameHeader { payload_len: (MAX_MEDIA_FRAME_BYTES as u32) + 1, ..fhdr };
        assert!(MediaFrameHeader::decode(&bad_fhdr.encode()).is_err());

        let url_ok = BrowserUrlSharePayload {
            event_id: "u1".into(),
            url: "https://404os.org/docs".into(),
            title: Some("Docs".into()),
            require_confirmation: true,
        };
        url_ok.validate().unwrap();
        let url_bad = BrowserUrlSharePayload {
            url: "javascript:alert(1)".into(),
            ..url_ok
        };
        assert!(url_bad.validate().is_err());

        let stream = StreamControlPayload {
            stream_id: "s1".into(),
            kind: "screen".into(),
            camera_facing: None,
            width: 1280,
            height: 720,
            fps: 24,
            quality: 75,
            codec: "mjpeg".into(),
        };
        stream.validate().unwrap();

        let ev = RemoteInputEventPayload {
            session_id: "r1".into(),
            kind: "tap".into(),
            x_norm: 0.5,
            y_norm: 0.5,
            dx: 0.0,
            dy: 0.0,
            text: None,
            key_code: None,
        };
        ev.validate().unwrap();
        assert!(RemoteInputEventPayload { x_norm: 1.5, ..ev }.validate().is_err());
    }
}
