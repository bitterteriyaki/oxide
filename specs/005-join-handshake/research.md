# Research: Join Handshake

## 1. Wire format of the 1.0 handshake and login request

- **Decision**: all values are big-endian; `string16` is a `u16` length
  in UTF-16 code units followed by that many UTF-16BE units (as in
  feature 001).

  | Direction | Packet | Fields |
  |-----------|--------|--------|
  | client → server | `0x02` handshake | `string16` username |
  | server → client | `0x02` handshake | `string16` connection hash: `"-"` means offline, no account check |
  | client → server | `0x01` login request | `i32` protocol version, `string16` username, then 16 placeholder bytes (`i64` seed, `i32`, four `i8`/`u8`) |
  | server → client | `0xFF` kick | `string16` reason (unchanged) |

  The 16 placeholder bytes carry fields that only matter in the server's
  reply; the client sends zeros. They are read and ignored.
- **Rationale**: this is exactly what the project's earlier single-crate
  server read and wrote (commit `92bab42`, `src/main.rs` `login()` and
  `src/packet.rs`). A real 1.0 client joined that server, which makes it
  the best source available; it also matches the pre-1.3 protocol as
  documented by the community (wiki.vg "Pre-release protocol").
- **Alternatives considered**: parsing `username;host:port` in the
  handshake. That form came with later versions; the 1.0 client sends
  the bare username, and a `;` would fail the username rule anyway.

## 2. Offline mode reply

- **Decision**: always reply `"-"`.
- **Rationale**: the spec's FR-011 and assumption: Mojang's legacy
  session endpoints are gone, so online mode cannot work. Sending a hash
  would make the client try to authenticate and fail.
- **Alternatives considered**: `"+"` (password servers, never used by
  vanilla) and a random hash (online mode): both rejected.

## 3. Where the code lives

- **Decision**: `oxide-protocol` gets the constants, the reply encoder
  and `is_valid_username`. A new crate, `oxide-net`, reads packets from
  any `AsyncRead` (`read_username`, `read_login_request`).
  `crates/oxide/src/join.rs` runs the flow: checks, kicks and logs.

  Changed during implementation (2026-12-05): the reading first lived in
  `join.rs`. The user asked for a separate crate, so that reading
  packets, which will grow with every feature, has its own home outside
  the server crate.
- **Rationale**: keeps `oxide-protocol` free of I/O and dependencies, as
  in feature 001, and keeps the decision logic testable through raw
  bytes in integration tests.
- **Alternatives considered**: reading in `oxide-protocol` (would give it a
  tokio dependency); keeping it in `join.rs` (the first version); a sync,
  buffer-based parser in `oxide-protocol`. It would need its own framing (the
  protocol has no length prefix), which is more code than reading fields
  directly from the stream.

## 4. Reading strings safely

- **Decision**: read the `u16` length first.
  - In the handshake, a length of 0 or above 16 means the username is
    invalid: read the text and throw it away (into a sink, at most
    128 KiB, nothing stored), then kick with "Invalid username".
  - In the login request, the same lengths mean the name cannot equal
    the handshake's: same kick.
  - Otherwise read exactly `2 × length` bytes with one `read_exact` and
    decode them. Unpaired surrogates fail the decode, which is malformed
    data (drop, no reply).
- **Rationale**: the buffer is at most 32 bytes, so a hostile length never
  causes a large allocation. The text must still be consumed: found in testing,
  closing a socket with unread input makes Linux send a TCP reset, and the
  client can lose the kick. Checking the length first is also what lets a
  17-character name get "Invalid username" (spec US3) instead of a silent drop.
- **Alternatives considered**: a generic `read_string16(max)` that errors
  above `max`. It would turn too-long names into silent drops, which the
  spec does not allow.

## 5. Timeouts

- **Decision**: the existing 5-second `READ_TIMEOUT` applies to each
  message: the first byte (as today), the rest of the handshake, and the
  whole login request. A timeout drops the connection without a reply.
- **Rationale**: the spec's "silence for longer than 5 seconds at any
  step". Bounding each message (not each field) also covers a client
  that stops in the middle of a message, with one timeout call per
  message.
- **Alternatives considered**: one deadline for the whole exchange
  (simpler, but a user who leaves the client at the login step would
  count toward the handshake budget; not what the spec says); a timeout
  per field (more code for no visible difference).

## 6. Effect on existing behaviour and tests

- **Decision**: the server-list ping is untouched. A first byte other
  than `0xFE` and `0x02` is still kicked with "Joining is not supported
  yet" (spec FR-010). `ping.rs`'s `join_attempt_is_kicked` currently
  sends `0x02`, which now starts a handshake; it changes to send `0x01`
  (a bare login request without a handshake), which keeps the old
  behaviour.
- **Rationale**: keeps the old test meaningful with the smallest change.
- **Alternatives considered**: deleting the test (would lose coverage of
  the "other first byte" path).

## 7. Unexpected packet after the handshake

- **Decision**: anything other than `0x01` after the handshake reply
  drops the connection with a `debug` line. This includes `0xFF`, which
  the client sends when the player cancels.
- **Rationale**: the protocol has no length prefix, so an unknown packet
  cannot be skipped; there is nothing useful to answer.

## 8. Logging

- **Decision**: one `INFO` line per login request read, inside the
  existing `conn{peer=…}` span, worded as in
  [contracts/log-output.md](contracts/log-output.md). The handshake
  itself and drops stay at `debug`. The `debug` outcome line that every
  connection already logs stays.
- **Rationale**: FR-008 and SC-005. Operators see join attempts at the
  default level; pings and noise stay at `debug`, as in feature 003.
