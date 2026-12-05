# Contract: Join Handshake on the Wire (protocol 22)

All integers are big-endian. `string16(s)` is a `u16` count of UTF-16
code units, then the UTF-16BE units of `s`. `kick(s)` is `FF`
`string16(s)`.

## Happy path (offline mode)

```text
client → 02  string16("Steve")
server → 02  string16("-")                     = 02 00 01 00 2D
client → 01  i32(22)  string16("Steve")  16 bytes (ignored)
server → kick("Joining is not supported yet"), then closes
```

## Refusals

| Client sends | Server sends, then closes |
|--------------|---------------------------|
| handshake with an invalid name (length 0, length > 16, or a character outside `A-Z a-z 0-9 _`) | `kick("Invalid username")`, no handshake reply |
| login request with version < 22 | `kick("Outdated client!")` |
| login request with version > 22 | `kick("Outdated server!")` |
| login request, version 22, name different from the handshake's | `kick("Invalid username")` |

Checks run in the order of the table; only the first failure is sent.

## Dropped without a reply

- No complete message within 5 seconds (before or after the handshake,
  or stopped in the middle of one).
- A string whose UTF-16 does not decode.
- After the handshake reply, a first byte other than `01` (including the
  client's own `FF` disconnect).

## Unchanged

- `FE` gets the status reply from feature 004.
- Any first byte other than `FE` and `02` gets
  `kick("Joining is not supported yet")`.
