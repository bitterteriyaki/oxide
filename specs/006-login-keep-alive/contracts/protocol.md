# Contract: Login Acceptance and Keep-Alive on the Wire (protocol 22)

All integers are big-endian. `string16(s)` and `kick(s)` are as in
feature 005 ([protocol.md](../../005-join-handshake/contracts/protocol.md)).

## Happy path (offline mode, `max_players = 20`)

```text
client → 02  string16("Steve")
server → 02  string16("-")
client → 01  i32(22)  string16("Steve")  16 bytes (ignored)
server → login acceptance (below)
server → 00 i32(1)                      after ~1 s
client → 00 i32(0)                      the client's own, once a second
server → 00 i32(2)                      after ~2 s
client → 00 i32(1)                      the client's echo
…
client → FF string16("disconnect.quitting")
server closes
```

## Login acceptance bytes (`max_players = 20`)

```text
01                        packet id
00 00 00 01               entity id 1
00 00                     string16("")
00 00 00 00 00 00 00 00   seed 0
00 00 00 00               game mode 0 (survival)
00                        dimension 0 (overworld)
01                        difficulty 1 (easy)
80                        world height 128
14                        max players 20
```

The last byte is `min(max_players, 127)`: `max_players = 500` sends `7F`.

## Keep-alive bytes

`keep_alive(258)` = `00 00 00 01 02`.

## After the acceptance

| Client sends | Server does |
|--------------|-------------|
| `00` + `i32` | reads it, stays connected |
| `FF` + `string16` (≤ 100 units) | closes; left: quit |
| `FF` + `string16` longer than 100 units | closes; left: malformed data |
| any other first byte | closes; left: unexpected packet |
| nothing for 60 s (or an incomplete packet for 60 s) | closes; left: timed out |
| closes the connection | left: connection lost |

The server never kicks after the acceptance; it just closes.

## Unchanged

- Every refusal of feature 005 (versions, usernames, drops before the
  login) sends the same bytes as before.
- `FE` gets the status reply of feature 004, with 0 players online.
- A first byte other than `FE` and `02` gets
  `kick("Joining is not supported yet")`.
