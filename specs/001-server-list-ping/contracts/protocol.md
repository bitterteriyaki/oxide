# Contract: Minecraft 1.0 Wire Protocol (subset)

Protocol 22, TCP port 25565. All integers are big-endian.

## Types

- **string16**: `u16` length in UTF-16 code units, then that many UTF-16BE
  code units.

## Client → server

The server reads exactly one byte, the packet id, and nothing after it.

| First byte | Meaning | Server action |
|------------|---------|---------------|
| `0xFE` | Server list ping (no payload) | Send status kick, close |
| anything else (e.g. `0x02` handshake) | Join attempt / unknown | Send join kick, close |
| none within 5 s, or EOF | Idle / closed | Close, send nothing |

## Server → client

### `0xFF` Kick

| Field | Type |
|-------|------|
| id | `u8` = `0xFF` |
| reason | string16 |

**Status kick**: reason = `<motd>§<online>§<max>` =
`An oxide server§0§20` (20 code units).

```text
FF 00 14 00 41 00 6E 00 20 00 6F 00 78 00 69 00 64 00 65 00 20
00 73 00 65 00 72 00 76 00 65 00 72 00 A7 00 30 00 A7 00 32 00 30
```

**Join kick**: reason = `Joining is not supported yet`.

## Library API (`oxide-protocol`)

The pure functions the binary uses. The tests above pin their output.

| Item | Purpose |
|------|---------|
| `SERVER_LIST_PING: u8 = 0xFE` | Packet id of the ping |
| `kick(reason: &str) -> Vec<u8>` | Encode a `0xFF` packet |
| `status(motd: &str, online: u32, max: u32) -> Vec<u8>` | Status kick, built on `kick` |
