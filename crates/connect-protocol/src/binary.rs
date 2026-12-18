use crate::error::ProtocolError;

/// Magic header bytes identifying a dedicated 404 Connect binary transfer stream.
pub const BINARY_STREAM_MAGIC: [u8; 4] = *b"404B";
pub const BINARY_STREAM_HEADER_LEN: usize = 32;

/// Binary stream flags (bitmask in `BinaryStreamHeader::flags`).
pub const BINARY_FLAG_PUSH: u16 = 0x0001;
pub const BINARY_FLAG_PULL: u16 = 0x0002;
pub const BINARY_FLAG_HAS_OFFSET: u16 = 0x0004;

/// Fixed-size 32-byte header for dedicated binary TCP streams (file/media payloads).
///
/// Layout (big-endian):
/// - `[0..4]`   magic (`b"404B"`)
/// - `[4..6]`   protocol version (`u16`)
/// - `[6..8]`   flags (`u16`)
/// - `[8..24]`  transfer UUID bytes (`[u8; 16]`)
/// - `[24..32]` payload length (`u64`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryStreamHeader {
    pub version: u16,
    pub flags: u16,
    pub transfer_id: [u8; 16],
    pub payload_len: u64,
}

impl BinaryStreamHeader {
    pub fn encode(&self) -> [u8; BINARY_STREAM_HEADER_LEN] {
        let mut buf = [0u8; BINARY_STREAM_HEADER_LEN];
        buf[0..4].copy_from_slice(&BINARY_STREAM_MAGIC);
        buf[4..6].copy_from_slice(&self.version.to_be_bytes());
        buf[6..8].copy_from_slice(&self.flags.to_be_bytes());
        buf[8..24].copy_from_slice(&self.transfer_id);
        buf[24..32].copy_from_slice(&self.payload_len.to_be_bytes());
        buf
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() != BINARY_STREAM_HEADER_LEN {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "expected {BINARY_STREAM_HEADER_LEN} bytes, got {}",
                buf.len()
            )));
        }
        if buf[0..4] != BINARY_STREAM_MAGIC {
            return Err(ProtocolError::InvalidBinaryHeader(
                "invalid binary stream magic".into(),
            ));
        }
        let version = u16::from_be_bytes([buf[4], buf[5]]);
        if version != 1 {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "unsupported binary stream version {version}"
            )));
        }
        let flags = u16::from_be_bytes([buf[6], buf[7]]);
        let mut transfer_id = [0u8; 16];
        transfer_id.copy_from_slice(&buf[8..24]);
        let payload_len = u64::from_be_bytes(buf[24..32].try_into().expect("slice is 8 bytes"));

        Ok(Self {
            version,
            flags,
            transfer_id,
            payload_len,
        })
    }
}

/// Magic header bytes identifying a dedicated 404 Connect binary media/screen stream (`b"404S"`).
pub const MEDIA_STREAM_MAGIC: [u8; 4] = *b"404S";
pub const MEDIA_STREAM_HEADER_LEN: usize = 24;
pub const MEDIA_FRAME_HEADER_LEN: usize = 24;
pub const MAX_MEDIA_FRAME_BYTES: usize = 4 * 1024 * 1024;

pub const MEDIA_KIND_CAMERA: u16 = 1;
pub const MEDIA_KIND_SCREEN: u16 = 2;

/// 24-byte stream preamble for dedicated mTLS video/screen streams (`404S`).
///
/// Layout (big-endian):
/// - `[0..4]`  magic (`b"404S"`)
/// - `[4..6]`  version (`u16`, must be `1`)
/// - `[6..8]`  kind (`u16`: `1` = camera, `2` = screen)
/// - `[8..24]` stream UUID bytes (`[u8; 16]`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaStreamHeader {
    pub version: u16,
    pub kind: u16,
    pub stream_id: [u8; 16],
}

impl MediaStreamHeader {
    pub fn encode(&self) -> [u8; MEDIA_STREAM_HEADER_LEN] {
        let mut buf = [0u8; MEDIA_STREAM_HEADER_LEN];
        buf[0..4].copy_from_slice(&MEDIA_STREAM_MAGIC);
        buf[4..6].copy_from_slice(&self.version.to_be_bytes());
        buf[6..8].copy_from_slice(&self.kind.to_be_bytes());
        buf[8..24].copy_from_slice(&self.stream_id);
        buf
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() != MEDIA_STREAM_HEADER_LEN {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "expected {MEDIA_STREAM_HEADER_LEN} bytes for media header, got {}",
                buf.len()
            )));
        }
        if buf[0..4] != MEDIA_STREAM_MAGIC {
            return Err(ProtocolError::InvalidBinaryHeader(
                "invalid media stream magic".into(),
            ));
        }
        let version = u16::from_be_bytes([buf[4], buf[5]]);
        if version != 1 {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "unsupported media stream version {version}"
            )));
        }
        let kind = u16::from_be_bytes([buf[6], buf[7]]);
        if kind != MEDIA_KIND_CAMERA && kind != MEDIA_KIND_SCREEN {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "unsupported media stream kind {kind}"
            )));
        }
        let mut stream_id = [0u8; 16];
        stream_id.copy_from_slice(&buf[8..24]);
        Ok(Self {
            version,
            kind,
            stream_id,
        })
    }
}

/// 24-byte per-frame header sent sequentially on an open `404S` media stream.
///
/// Layout (big-endian):
/// - `[0..8]`   frame sequence (`u64`)
/// - `[8..16]`  sender monotonic/epoch ms timestamp (`u64`)
/// - `[16..18]` width (`u16`)
/// - `[18..20]` height (`u16`)
/// - `[20..24]` payload length (`u32`, <= `MAX_MEDIA_FRAME_BYTES`)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaFrameHeader {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub width: u16,
    pub height: u16,
    pub payload_len: u32,
}

impl MediaFrameHeader {
    pub fn encode(&self) -> [u8; MEDIA_FRAME_HEADER_LEN] {
        let mut buf = [0u8; MEDIA_FRAME_HEADER_LEN];
        buf[0..8].copy_from_slice(&self.seq.to_be_bytes());
        buf[8..16].copy_from_slice(&self.timestamp_ms.to_be_bytes());
        buf[16..18].copy_from_slice(&self.width.to_be_bytes());
        buf[18..20].copy_from_slice(&self.height.to_be_bytes());
        buf[20..24].copy_from_slice(&self.payload_len.to_be_bytes());
        buf
    }

    pub fn decode(buf: &[u8]) -> Result<Self, ProtocolError> {
        if buf.len() != MEDIA_FRAME_HEADER_LEN {
            return Err(ProtocolError::InvalidBinaryHeader(
                "invalid media frame header length".into(),
            ));
        }
        let seq = u64::from_be_bytes(buf[0..8].try_into().expect("8 bytes"));
        let timestamp_ms = u64::from_be_bytes(buf[8..16].try_into().expect("8 bytes"));
        let width = u16::from_be_bytes([buf[16], buf[17]]);
        let height = u16::from_be_bytes([buf[18], buf[19]]);
        let payload_len = u32::from_be_bytes(buf[20..24].try_into().expect("4 bytes"));
        if payload_len == 0 || (payload_len as usize) > MAX_MEDIA_FRAME_BYTES {
            return Err(ProtocolError::InvalidBinaryHeader(format!(
                "media frame payload_len {payload_len} out of bounds"
            )));
        }
        Ok(Self {
            seq,
            timestamp_ms,
            width,
            height,
            payload_len,
        })
    }
}
