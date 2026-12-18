use connect_protocol::{Packet, ProtocolError, MAX_PACKET_BYTES};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::error::CoreError;

/// Write a length-prefixed JSON control packet (`u32` big-endian length + UTF-8 JSON bytes).
pub async fn write_packet<W: AsyncWrite + Unpin>(
    writer: &mut W,
    packet: &Packet,
) -> Result<(), CoreError> {
    let bytes = packet.to_bytes()?;
    let len = u32::try_from(bytes.len()).map_err(|_| ProtocolError::PacketTooLarge {
        max: MAX_PACKET_BYTES,
        actual: bytes.len(),
    })?;
    writer.write_all(&len.to_be_bytes()).await?;
    writer.write_all(&bytes).await?;
    writer.flush().await?;
    Ok(())
}

/// Read and strictly validate a length-prefixed JSON control packet.
pub async fn read_packet<R: AsyncRead + Unpin>(reader: &mut R) -> Result<Packet, CoreError> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf).await?;
    read_packet_with_len_prefix(reader, len_buf).await
}

/// Read and strictly validate a JSON control packet whose 4-byte length prefix was already read.
pub async fn read_packet_with_len_prefix<R: AsyncRead + Unpin>(
    reader: &mut R,
    len_buf: [u8; 4],
) -> Result<Packet, CoreError> {
    let len = u32::from_be_bytes(len_buf) as usize;
    if len == 0 {
        return Err(CoreError::Protocol(ProtocolError::EmptyPacket));
    }
    if len > MAX_PACKET_BYTES {
        return Err(CoreError::Protocol(ProtocolError::PacketTooLarge {
            max: MAX_PACKET_BYTES,
            actual: len,
        }));
    }

    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf).await?;
    let packet = Packet::from_bytes_validated(&buf)?;
    Ok(packet)
}
