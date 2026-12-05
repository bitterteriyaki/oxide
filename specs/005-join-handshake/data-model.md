# Data Model: Join Handshake

## Username

| Rule | Value |
|------|-------|
| Length | 1 to 16 characters |
| Characters | ASCII letters, digits, `_` |
| Comparison at login | exact (case-sensitive) match with the handshake's |

Anything else is invalid and gets "Invalid username".

## Login request (received, protocol 22)

| Field | Type | Used |
|-------|------|------|
| protocol version | `i32` | compared with 22 |
| username | `string16` | compared with the handshake's |
| placeholders | 16 bytes | ignored |

## Connection states

```text
first byte ── 0xFE ──► status reply ──► closed            (unchanged)
           ── 0x02 ──► read username
                         ├─ invalid ──► kick "Invalid username"
                         └─ valid ──► reply "-" ──► await login request
                                                     ├─ not 0x01 ──► closed
                                                     └─ 0x01 ──► checks
           ── other ─► kick "Joining is not supported yet" (unchanged)

checks (first failure wins):
  version < 22          → kick "Outdated client!"
  version > 22          → kick "Outdated server!"
  username ≠ handshake  → kick "Invalid username"
  otherwise             → kick "Joining is not supported yet"
```

Silence over 5 seconds while reading any message, or malformed data,
closes the connection without a reply. Every path ends with the
connection closed; nobody stays connected yet.

## Disconnect messages

| Message | When |
|---------|------|
| `Invalid username` | invalid handshake name, or a different name at login |
| `Outdated client!` | login protocol version below 22 |
| `Outdated server!` | login protocol version above 22 |
| `Joining is not supported yet` | all checks pass, or a first byte other than a ping or a handshake |
