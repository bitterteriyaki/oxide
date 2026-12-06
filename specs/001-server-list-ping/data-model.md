# Data Model: Server List Ping

There is no storage or mutable state. The one entity is fixed at compile
time.

## Server status

| Field | Value | Notes |
|-------|-------|-------|
| motd | `an oxide server` | Must not contain `§` (it is the field separator). |
| online | `0` | Always 0; nobody can join in this version. |
| max | `20` | |

Encoded as the kick reason `an oxide server§0§20` (see
[contracts/protocol.md](contracts/protocol.md)).

## Connection lifecycle

```text
accepted ──read 1 byte (≤ 5 s)──┬─ 0xFE ──────────► send status kick ─► closed
                                ├─ other byte ────► send join kick ───► closed
                                └─ EOF/timeout/err ─────────────────────► closed
```

A connection never outlives a single reply. No state is shared between
connections.
