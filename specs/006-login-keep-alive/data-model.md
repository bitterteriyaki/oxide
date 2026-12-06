# Data Model: Login Keep-Alive

## Login acceptance (sent, protocol 22)

| Field | Type | Value |
|-------|------|-------|
| entity id | `i32` | `1` |
| (unused) | `string16` | empty |
| seed | `i64` | `0` |
| game mode | `i32` | `0` (survival) |
| dimension | `i8` | `0` (overworld) |
| difficulty | `i8` | `1` (easy) |
| world height | `u8` | `128` |
| max players | `u8` | configured `max_players`, capped at 127 |

The same bytes go to every player; they are encoded once at startup.

## Keep-alive (both directions)

| Field | Type | Rule |
|-------|------|------|
| id | `i32` | sent: 1, 2, 3, … (wrapping); received: any, ignored |

## Disconnect (received)

| Field | Type | Rule |
|-------|------|------|
| reason | `string16` | at most 100 code units; longer is malformed |

## Connection states

```text
… feature 005 checks ── all pass ──► send acceptance, log "joined"
                                        │
                                        ▼
                                    playing ◄──┐
                                        │      │ every 1 s: send keep-alive
                                        │      │ keep-alive received
                                        ├──────┘
            0xFF disconnect ────────────┼──► left: quit
            EOF / reset / write error ──┼──► left: connection lost
            60 s without a whole packet ┼──► left: timed out
            other id / malformed data ──┴──► left: <error>
```

Every exit closes the connection and logs exactly one `left` line. The
refusal paths of feature 005 are unchanged.

## Leave reasons

| Reason | Cause |
|--------|-------|
| `quit` | the client sent `0xFF` |
| `connection lost` | end of stream, connection reset, or a failed write |
| `timed out` | 60 seconds without a whole packet |
| `unexpected packet 0xNN` | an id other than `0x00` and `0xFF` |
| `malformed data (<error>)` | a reason over 100 code units, or invalid UTF-16 |
