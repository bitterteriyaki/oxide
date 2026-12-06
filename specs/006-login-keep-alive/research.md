# Research: Login Keep-Alive

## 1. Wire format of the login acceptance and keep-alive

- **Decision**: all values big-endian, `string16` as in feature 005.

  | Direction | Packet | Fields |
  |-----------|--------|--------|
  | server → client | `0x01` login | `i32` entity id, `string16` unused (empty), `i64` seed, `i32` game mode, `i8` dimension, `i8` difficulty, `u8` world height, `u8` max players |
  | both | `0x00` keep-alive | `i32` id |
  | client → server | `0xFF` disconnect | `string16` reason |

- **Rationale**: this is what the project's earlier single-crate server
  wrote (commit `92bab42`, `src/packet.rs` `login()` and `keep_alive()`,
  with byte-exact unit tests). A real 1.0 client joined that server and
  played on it, so the layout is proven. It matches the community's
  pre-1.3 protocol notes (wiki.vg "Pre-release protocol").
- **Alternatives considered**: none; the client accepts only this layout.

## 2. Fixed values in the login acceptance

- **Decision**:

  | Field | Value | Meaning |
  |-------|-------|---------|
  | entity id | `1` | the player's own entity |
  | seed | `0` | unused by the client without a world |
  | game mode | `0` | survival |
  | dimension | `0` | overworld |
  | difficulty | `1` | easy, the vanilla 1.0 default |
  | world height | `128` | the 1.0 build height |
  | max players | `min(max_players, 127)` | see below |

- **Rationale**: the spec fixes survival, overworld and height 128. Easy
  is what a fresh vanilla 1.0 server uses. Entity id 1 avoids 0, which
  some clients treat as "no entity".
- **Max players**: the field is a single byte, and the 1.0 client reads it
  as a signed Java `byte`. Values from 128 up would wrap to negative
  numbers, so the server sends the configured `max_players` capped at 127.
  The client only uses it to lay out the player list (Tab), which cannot
  even be opened on "Downloading terrain...". The server list keeps
  showing the full configured value (feature 004).
- **Alternatives considered**: truncating like vanilla (`(byte) n`, gives
  nonsense such as `-48` for 2000); a fixed 20 (would ignore the config
  for no reason).

## 3. What the 1.0 client sends while it waits for the world

- **Decision**: only keep-alives (`0x00`) and, when the player leaves,
  the disconnect (`0xFF`). Anything else is an unexpected packet.
- **Rationale**: in the 1.0 client, the "Downloading terrain..." screen
  sends a keep-alive with id 0 every 20 ticks (once a second), and the
  client answers each server keep-alive with one carrying the same id.
  The player entity only ticks, and so only sends movement packets,
  once the chunk under it exists, which never happens without chunks.
  This is from memory of the decompiled 1.0 client and is confirmed by
  quickstart scenario 1: if a real client stays connected for 5 minutes,
  nothing else was sent (an unknown packet closes the connection and is
  logged).
- **Alternatives considered**: also accepting movement packets
  (`0x0A`-`0x0D`) and ignoring them. More code for packets the client
  does not send yet; they come with the spawn feature.

## 4. Keep-alive interval and ids

- **Decision**: send a keep-alive every **1 second**, ids counting up
  from 1 (wrapping). Received ids are not checked.
- **Rationale**: well under the spec's 5-second bound (FR-003) and the
  client's own 60-second read timeout, and the same cadence as the
  client's keep-alives and the vanilla server (every 20 ticks). Ids only
  matter for latency, which nothing measures yet (spec assumption). The
  earlier implementation used 5 seconds, which worked but sits exactly
  on the spec's bound.
- **Alternatives considered**: 5 seconds (no margin against FR-003);
  random ids like vanilla (no use without latency).

## 5. Idle timeout

- **Decision**: after the login is accepted, each incoming packet must
  arrive in full within **60 seconds** of the end of the previous one.
  Otherwise the connection is closed without a kick and logged as timed
  out. Up to the login, the 5-second `READ_TIMEOUT` of feature 005 stays.
- **Rationale**: the spec's 60 seconds (vanilla's 1200 ticks). Since the
  client sends a keep-alive every second, a healthy client is never near
  the limit. A kick would not be seen: the client either stopped or lost
  the connection.
- **Alternatives considered**: a kick with "Timed out" (one more packet
  nobody reads); resetting the timer on partial data (a slow-drip client
  could hold the connection forever).

## 6. Reading and writing at the same time

- **Decision**: after the login, the connection runs one loop in its own
  task. The stream is split into a read half and a write half. A
  `tokio::select!` waits on two things: the next whole client packet
  (with the 60-second timeout around it), and a 1-second interval tick
  that writes a keep-alive. The read future is pinned once per packet and
  polled again after each tick, so a tick in the middle of a packet does
  not lose bytes.
- **Rationale**: the least code that is correct. Reading field by field
  is not cancel-safe, so the read future must survive ticks rather than
  be recreated. No channel or extra task is needed while the connection
  only sends keep-alives.
- **Alternatives considered**: a writer task fed by a channel, as in
  `92bab42`. Needed once other players' events must reach a connection;
  premature now. Recreating the read inside `select!` each loop: loses
  bytes when the tick fires mid-packet.

## 7. Where the code lives

- **Decision**:
  - `oxide-protocol`: `id::KEEP_ALIVE`, the `LoginAccept` values and
    their encoder `login_accept()`, and `keep_alive(id)`.
  - `oxide-net`: `read_play_packet()`, returning a `PlayPacket`
    (`KeepAlive { id }` or `Disconnect { reason }`); unknown ids are an
    `InvalidData` error naming the id. A bounded `read_string16(max)`
    reads the disconnect reason (at most 100 code units, as vanilla).
  - `oxide`: `handler/play.rs`, the loop of §6, generic over
    `AsyncRead`/`AsyncWrite` so it is unit-tested on in-memory pipes with
    a paused clock. `handler/join.rs` sends the acceptance and calls it.
    `serve()` encodes the acceptance once (it depends only on
    `max_players`) and hands it to every connection, like the status.
- **Rationale**: keeps the split of feature 005: encoding in
  `oxide-protocol`, reading in `oxide-net`, flow and logs in `oxide`.
- **Alternatives considered**: passing `max_players` down and encoding
  per connection (same bytes every time).

## 8. Disconnect reason

- **Decision**: read the reason and log it only at `debug` (with `Debug`
  quoting). A reason longer than 100 code units is malformed data.
- **Rationale**: the vanilla client always sends `disconnect.quitting`,
  so it adds nothing at `info`. Reading it keeps the stream consistent;
  the 100 limit is vanilla's and bounds the buffer.

## 9. Testing

- **Decision**:
  - `oxide-protocol`: exact bytes of `login_accept()` (including the cap
    at 127) and `keep_alive()`.
  - `oxide-net`: keep-alive, disconnect, too-long reason, truncated
    packet, unknown id.
  - `oxide` unit tests for `play.rs` on `tokio::io::duplex` with
    `start_paused = true`: keep-alives every second, client keep-alives
    accepted, disconnect ends with "quit", closed pipe gives "connection
    lost", 60 seconds of silence give "timed out" (and 59 do not), an
    unknown id ends the loop.
  - `crates/oxide/tests/join.rs`: the happy path now expects the
    acceptance and then a keep-alive within 2 seconds; 100 parallel
    joins each get the acceptance and two keep-alives; the refusal tests
    stay as they are.
- **Rationale**: the 60-second paths cannot run on real sockets in a
  test suite; a paused clock makes them instant and exact. Real sockets
  still cover the wiring.
