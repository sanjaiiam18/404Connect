# 404 Connect — Wire Protocol Specification (v1)

## Control Packet Framing

Over mTLS 1.3 TCP sockets, every control packet is framed with a 4-byte big-endian unsigned length prefix (`u32`) followed by UTF-8 JSON bytes (`<= 65536` bytes).

Over UDP discovery sockets (`17160/udp`), each datagram carries a single JSON `device.discovered` packet (`<= 65536` bytes).

## JSON Envelope

```json
{
  "version": 1,
  "message_id": "550e8400-e29b-41d4-a716-446655440000",
  "type": "device.heartbeat",
  "timestamp": 1796200000,
  "payload": {
    "sequence": 1
  }
}
```

### Validation Rules

- Frame size: `1..=65536` bytes.
- `version`: Must equal `1`.
- `message_id`: `1..=128` ASCII alphanumeric, `-`, or `_` characters.
- `type`: Must be one of the known protocol message types.
- `timestamp`: Unix UTC seconds within `±300` seconds of local clock.
- `payload`: Must be a JSON object and must not contain raw binary blob keys (`file_bytes`, `binary_data`, `raw_bytes`, `blob`).

### Allowed Pre-Pairing Packet Types

Before a peer is trusted in `trust.db`, only the following packet types are accepted:

- `device.identity`
- `device.pair.request`
- `device.pair.accept`
- `device.pair.reject`
- `device.disconnect`

### Phase 3 Synchronization Packet Types & Envelope Fields

Synchronization packets include optional envelope tracking fields (`event_id`, `source_device_id`, `destination_device_id`) for event-driven routing, duplicate detection, and loop prevention:

- **Universal Clipboard**: `clipboard.update`, `clipboard.ack`, `clipboard.sync.request`
- **Wireless File Transfer**: `file.transfer.request`, `file.transfer.accept`, `file.transfer.reject`, `file.transfer.chunk`, `file.transfer.progress`, `file.transfer.complete`, `file.transfer.cancel`
- **Notification Bridge**: `notification.created`, `notification.dismiss`, `notification.ack`
- **Device Status**: `device.status`, `device.status.update`, `device.status.request`, `device.status.response`
- **Sync Engine Control**: `sync.event.ack`, `sync.event.error`

## Dedicated Binary Stream Header (`404B`)

Large binary transfers (files, media streams) travel on dedicated mTLS 1.3 binary TCP streams rather than JSON packets. Each binary stream begins with a fixed 32-byte big-endian header:

| Offset | Size | Field |
| --- | --- | --- |
| `0` | 4 | Magic (`404B`) |
| `4` | 2 | Version (`1`) |
| `6` | 2 | Flags (`0x0001` push, `0x0002` pull, `0x0004` has 8-byte offset preamble) |
| `8` | 16 | Transfer UUID bytes |
| `24` | 8 | Payload length (`u64`, or resume offset on pull requests) |
