# Research: Server List Ping

All Technical Context items were known. There was nothing marked NEEDS
CLARIFICATION, so this records the decisions.

## 1. How the 1.0 server-list ping works

- **Decision**: when the first byte from the client is `0xFE`, reply with
  a `0xFF` (kick) packet whose reason string is
  `<motd>§<online>§<max>`, then close the connection.
- **Rationale**: this is the 1.0 (protocol 22) behaviour. The client sends
  the single byte `0xFE` with no payload and parses the kick reason split
  on `§`. The previous oxide implementation (commit `92bab42`) used
  exactly this format and worked with a real 1.0 client.
- **Alternatives considered**: none; the client fixes the format. The
  `0xFE 0x01` and later JSON status formats belong to later versions.

## 2. What to do with a join attempt

- **Decision**: for any first byte other than `0xFE` (a join sends `0x02`
  handshake), reply with a `0xFF` kick reading
  `Joining is not supported yet` and close the connection. The handshake
  body is not parsed.
- **Rationale**: the 1.0 client shows a kick reason on its disconnect
  screen, which meets FR-004. Treating every non-ping byte the same also
  covers FR-006 (unexpected input) with no extra code.
- **Alternatives considered**: parsing the handshake first (more code, no
  user-visible gain), or closing silently (the client shows a confusing
  "end of stream" error, which fails FR-004).

## 3. Crate layout

- **Decision**: a two-crate workspace with `oxide-protocol` (pure lib)
  and `oxide` (binary plus a small lib for tests).
- **Rationale**: the user asked for multiple crates as needed, with
  minimal complexity. Encoding is the one piece with logic worth
  unit-testing on its own, and it will grow with each protocol version.
  Everything else is a few lines of I/O.
- **Alternatives considered**: a single crate (rejected because the user
  asked for a split); separate `net`, `config` or `server` crates
  (rejected because there is no code to put in them yet).

## 4. Runtime: tokio vs std threads

- **Decision**: tokio, with one task per connection.
- **Rationale**: it is cheap per connection, so many simultaneous pings
  and idle sockets are fine (FR-005, SC-003). The previous implementation
  used it, and later features (keep-alives, broadcasts) will need async
  anyway. `tokio::time::timeout` makes the idle-connection case one line.
- **Alternatives considered**: `std::net` with a thread per connection
  and `set_read_timeout` (no dependency, but it would be rewritten as soon
  as gameplay arrives).
- **Features**: `rt-multi-thread`, `macros`, `net`, `io-util`, `time`
  (not `full`).

## 5. Idle and broken connections

- **Decision**: wait at most 5 s for the first byte. On timeout, EOF or
  any I/O error, drop that connection and log one line to stderr. Errors
  never propagate out of the per-connection task.
- **Rationale**: this covers the spec's edge cases with the least code
  (FR-005, FR-006, SC-005).

## 6. Bind failure

- **Decision**: `main` returns `std::io::Result<()>`. If the bind fails,
  it prints `failed to bind 127.0.0.1:25565: <error>` and exits non-zero.
- **Rationale**: this meets the "port in use" edge case without an error
  crate.

## 7. String encoding

- **Decision**: string16, a big-endian `u16` count of UTF-16 code units
  followed by UTF-16BE data. `§` is U+00A7, which is one code unit.
- **Rationale**: this is the 1.0 wire format. All strings sent are fixed,
  short ASCII apart from `§`, well under the client's limit for kick
  reasons, so no length checks are needed at run time. A unit test
  asserts the fixed strings stay short.
