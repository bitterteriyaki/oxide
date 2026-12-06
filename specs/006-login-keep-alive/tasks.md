---

description: "Task list for the login-keep-alive feature"
---

# Tasks: Login Keep-Alive

**Input**: Design documents from `/specs/006-login-keep-alive/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/protocol.md, contracts/log-output.md, quickstart.md

**Tests**: included, because plan.md and research.md §9 specify them:
encoder tests in `oxide-protocol`, reader tests in `oxide-net`, paused-
clock unit tests of the play loop, and updates to
`crates/oxide/tests/join.rs`.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2)

## Path Conventions

Cargo workspace at the repository root. This feature touches:
- `crates/oxide-protocol/src/lib.rs` and `src/id.rs`;
- `crates/oxide-net/src/lib.rs`;
- `crates/oxide/Cargo.toml`, `src/lib.rs`, `src/handler/mod.rs`,
  `src/handler/join.rs` and a new `src/handler/play.rs`;
- `crates/oxide/tests/join.rs`;
- `README.md`.

`crates/oxide-config`, `crates/oxide/src/main.rs` and
`crates/oxide/tests/ping.rs` are not touched.

## Rules for every task

- Keep it as simple as possible: no new crates and no new external
  dependencies. `oxide-protocol` stays free of I/O and dependencies.
- All integers on the wire are big-endian; `string16` is a `u16` count of
  UTF-16 code units followed by the UTF-16BE units (research.md §1).
- Never allocate from an untrusted length before checking it.
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert!`/`assert_eq!` or early
  `return`.
- Log wording follows contracts/log-output.md exactly.
- Markdown stays within 80 columns (constitution I).

---

## Phase 1: Setup (Shared Infrastructure)

- [X] T001 In `crates/oxide/Cargo.toml`, add a tokio dev-dependency with
  the `test-util` feature (for `#[tokio::test(start_paused = true)]`):
  `tokio = { workspace = true, features = ["test-util"] }` under
  `[dev-dependencies]`. Run `cargo test` to confirm nothing changes.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: the encoders both stories use

**⚠️ CRITICAL**: no user story work can begin until this phase is
complete

- [X] T002 In `crates/oxide-protocol/src/id.rs` and `src/lib.rs`
  (research.md §1, data-model.md):
  - `id.rs`: add `pub const KEEP_ALIVE: u8 = 0x00;` ("Shows the
    connection is alive.") as the first constant; change the doc of
    `LOGIN` to "Login request, and the server's acceptance of it.". Docs
    in `id.rs` say only what the packet does, never its direction.
  - `lib.rs`: add `pub struct LoginAccept { pub entity_id: i32, pub seed:
    i64, pub game_mode: i32, pub dimension: i8, pub difficulty: i8, pub
    world_height: u8, pub max_players: u8 }` with a one-line doc per
    field (game mode "0 = survival, 1 = creative"; dimension "-1 =
    nether, 0 = overworld, 1 = end"; difficulty "0 = peaceful … 3 =
    hard").
  - `pub fn login_accept(accept: &LoginAccept) -> Vec<u8>`:
    `id::LOGIN`, `entity_id`, an empty `string16` ("unused in this
    direction"), `seed`, `game_mode`, `dimension`, `difficulty`,
    `world_height`, `max_players`, each big-endian.
  - `pub fn keep_alive(id: i32) -> Vec<u8>`: `id::KEEP_ALIVE` followed
    by `id`.
  - Unit tests: `login_accept` with entity id 1, seed 0, game mode 0,
    dimension 0, difficulty 1, height 128, max players 20 is exactly
    the 23 bytes of contracts/protocol.md ("Login acceptance bytes"),
    written as a commented `#[rustfmt::skip]` array;
    `keep_alive(258) == [0x00, 0x00, 0x00, 0x01, 0x02]`.

**Checkpoint**: `cargo test -p oxide-protocol` passes

---

## Phase 3: User Story 1 - Get in and stay connected (Priority: P1) 🎯 MVP

**Goal**: a passing login gets the acceptance, logs `Steve joined`, and
then receives a keep-alive every second while its keep-alives are read

**Independent Test**: a scripted client logs in as `Steve`, gets the 23
acceptance bytes, then keep-alives with ids 1, 2, 3 about a second apart

### Implementation for User Story 1

- [X] T003 [P] [US1] In `crates/oxide-net/src/lib.rs` (research.md §3,
  §7):
  - `pub enum PlayPacket { KeepAlive { id: i32 }, Unknown(u8) }`
    (`Debug, Clone, PartialEq, Eq`), documented as "a packet a client
    sends after its login was accepted". Doc of `Unknown`: "any other
    packet id; without a length prefix the stream cannot be read past
    it".
  - `pub async fn read_play_packet<R: AsyncRead + Unpin>(reader: &mut R)
    -> io::Result<PlayPacket>`: read the id; `id::KEEP_ALIVE` → read an
    `i32` and return `KeepAlive`; anything else → `Ok(Unknown(id))`
    without reading more. US2 adds the disconnect.
  - Unit tests: `[0x00, 0, 0, 0, 7]` gives `KeepAlive { id: 7 }` and
    leaves trailing bytes unread; `[0x03]` gives `Unknown(0x03)`;
    `[0x00, 0, 0]` is an error (truncated).
- [X] T004 [US1] Create `crates/oxide/src/handler/play.rs` (research.md
  §4–§6), module doc "The connection after the login is accepted: keep-
  alives until the player leaves.":
  - `const KEEP_ALIVE_INTERVAL: Duration = Duration::from_secs(1);`
  - `pub(crate) enum Left { ConnectionLost, UnexpectedPacket(u8) }`
    (`Debug`) with `Display`: `connection lost` and
    `unexpected packet 0x{id:02X}`. US2 adds the other reasons.
  - `pub(crate) async fn run<R, W>(mut reader: R, mut writer: W) -> Left`
    with `R: AsyncRead + Unpin, W: AsyncWrite + Unpin`:
    - `let mut ticker = tokio::time::interval_at(Instant::now() +
      KEEP_ALIVE_INTERVAL, KEEP_ALIVE_INTERVAL);` (first keep-alive one
      second after the acceptance) and `let mut id: i32 = 0;`.
    - Outer `loop`: create `let packet = read_play_packet(&mut reader);`
      and `tokio::pin!(packet);`, then an inner `loop` with
      `tokio::select!`: `result = &mut packet => break result`, and
      `_ = ticker.tick()` → `id = id.wrapping_add(1)` and
      `writer.write_all(&keep_alive(id)).await`; a write error returns
      `Left::ConnectionLost`. The pinned read survives ticks, so no
      bytes are lost mid-packet (research.md §6).
    - Match the result: `KeepAlive` → `continue` the outer loop;
      `Unknown(id)` → `Left::UnexpectedPacket(id)`; any `Err` →
      `Left::ConnectionLost`.
  - Unit tests in the same file, on `tokio::io::duplex(64 * 1024)` split
    with `tokio::io::split`, each `#[tokio::test(start_paused = true)]`:
    - `keep_alives_every_second`: spawn `run` on the server end; on the
      client end read 3 × 5 bytes; they are `keep_alive(1)`,
      `keep_alive(2)`, `keep_alive(3)`, read at 1 s, 2 s and 3 s after
      start (`tokio::time::Instant`).
    - `client_keep_alives_are_read`: write 10 client keep-alives
      (`[0x00, 0, 0, 0, 0]`) one second apart while reading the
      server's; then write `[0x03]`; `run` returns
      `UnexpectedPacket(0x03)`.
    - `closed_pipe_is_connection_lost`: drop the client end; `run`
      returns `ConnectionLost`.
- [X] T005 [US1] In `crates/oxide/src/handler/join.rs` (research.md §2,
  §7):
  - Add `pub(crate) fn acceptance(max_players: u32) -> Vec<u8>`:
    `login_accept(&LoginAccept { entity_id: 1, seed: 0, game_mode: 0,
    dimension: 0, difficulty: 1, world_height: 128, max_players:
    max_players.min(127) as u8 })`, documented with "the field is one
    signed byte on the 1.0 client, so the value is capped at 127".
  - `run` takes `accept: &[u8]` after `stream`. In the branch that
    passes every check, replace the "tried to join" kick with:
    `stream.write_all(accept).await?;`,
    `tracing::info!("{name} joined");`, then
    `let (reader, writer) = stream.split();`,
    `let left = super::play::run(reader, writer).await;`,
    `tracing::info!("{name} left: {left}");` (logged from `join.rs` for
    now; US2 moves it into `play.rs`), and `return Ok("player left")`.
    The refusal branches still kick and return `Ok("join refused")`.
  - Update the module doc: refusals end with a kick, a passing login
    with the play loop.
  - Unit tests: `acceptance(20)` ends with `0x14`, `acceptance(127)`
    with `0x7F`, and `acceptance(500)` and `acceptance(u32::MAX)` with
    `0x7F`.
- [X] T006 [US1] Wire the acceptance through:
  - `crates/oxide/src/handler/mod.rs`: add `mod play;`. `handle` takes
    `accept: &[u8]` after `status` and passes it to
    `join::run(&mut stream, accept)`. `JOIN_REFUSED`'s doc now says it is
    sent to "anything that is not a ping or a handshake".
  - `crates/oxide/src/lib.rs`: in `serve`, build
    `let accept: Arc<[u8]> = handler::acceptance(max_players).into();`
    next to `status` (re-export `acceptance` from `handler` with
    `pub(crate) use join::acceptance;`), clone it per connection like
    `status`, and pass it to `handle`. Update `serve`'s doc: "Players
    who pass the join checks stay connected until they leave."
- [X] T007 [US1] In `crates/oxide/tests/join.rs`:
  - Add `const ACCEPT: [u8; 23]`, the acceptance bytes for
    `max_players = 20` from contracts/protocol.md, and a helper
    `async fn accepted(addr, name) -> TcpStream` that shakes, sends
    `login(22, name)`, reads exactly 23 bytes and asserts they equal
    `ACCEPT`.
  - Replace `valid_login_is_told_not_supported` with
    `valid_login_is_accepted`: `accepted(addr, "Steve")`, then within 2
    seconds read 5 bytes equal to `oxide_protocol::keep_alive(1)`.
  - Change `hundred_parallel_joins`: 100 tasks call `accepted` with
    names `p0`…`p99` and each reads two keep-alives (`keep_alive(1)`
    and `keep_alive(2)`); everything finishes within 4 seconds.
  - The refusal tests (`older_client_is_outdated`, …) keep using
    `join()` and stay unchanged.

**Checkpoint**: `cargo test` passes; quickstart scenarios 1 and 3 can be
checked

---

## Phase 4: User Story 2 - The operator sees when a player leaves (Priority: P2)

**Goal**: the play loop ends on a disconnect, a lost connection, 60
seconds of silence, or bad data, and logs one `left` line with the right
reason

**Independent Test**: after logging in, a scripted client sends
`FF string16("bye")` (left: quit), closes the socket (left: connection
lost), or stays silent (left: timed out after 60 s)

### Implementation for User Story 2

- [X] T008 [P] [US2] In `crates/oxide-net/src/lib.rs` (research.md §8,
  data-model.md "Disconnect"):
  - `pub async fn read_string16<R>(reader: &mut R, max: u16) ->
    io::Result<String>`: read the `u16` length; above `max` →
    `InvalidData` error "string of {len} code units, longer than {max}"
    without reading more; otherwise read `2 × len` bytes and decode as
    in `read_username` (move the decoding into a private helper
    `decode_utf16(&[u8]) -> io::Result<String>` used by both).
  - `pub const MAX_DISCONNECT_REASON_LEN: u16 = 100;` ("reason: at most
    100 code units; longer is malformed").
  - `PlayPacket` gains `Disconnect { reason: String }`;
    `read_play_packet` handles `id::KICK` with
    `read_string16(reader, MAX_DISCONNECT_REASON_LEN)`.
  - Unit tests: `FF string16("disconnect.quitting")` gives
    `Disconnect`; a reason of exactly 100 units is read; 101 units is
    `InvalidData`; `read_string16` with an unpaired surrogate is
    `InvalidData`.
- [X] T009 [US2] In `crates/oxide/src/handler/play.rs` (research.md §5,
  data-model.md "Leave reasons"):
  - `const IDLE_TIMEOUT: Duration = Duration::from_secs(60);`
  - `Left` gains `Quit`, `TimedOut` and `Malformed(io::Error)`;
    `Display`: `quit`, `timed out`, `malformed data ({error})`.
  - Wrap the pinned read: `tokio::time::timeout(IDLE_TIMEOUT,
    read_play_packet(&mut reader))`. Elapsed → `Left::TimedOut`;
    `Disconnect { reason }` → `tracing::debug!("disconnect reason
    {reason:?}")` and `Left::Quit`; `Err` with kind `InvalidData` →
    `Left::Malformed(e)`; any other `Err` → `Left::ConnectionLost`.
  - `run` takes `name: &str` as its first argument and logs
    `tracing::info!("{name} left: {left}")` itself before returning
    (target `oxide::handler::play`, contracts/log-output.md); remove the
    line from `join.rs`.
  - Unit tests (paused clock, as in T004):
    - `disconnect_is_quit`: write `FF string16("bye")` → `Quit`.
    - `silence_times_out_after_60_seconds`: send nothing (but keep
      reading keep-alives so the pipe never fills) → `TimedOut`, exactly
      60 s after start.
    - `keep_alive_resets_the_timeout`: send one keep-alive at 59 s →
      `TimedOut` at 119 s.
    - `long_reason_is_malformed`: `FF` with a 101-unit reason →
      `Malformed`.
- [X] T010 [US2] In `crates/oxide/tests/join.rs`, add
  `disconnect_closes_the_connection`: `accepted(addr, "Steve")`, write
  `FF` + `string16("bye")`, and the server closes the connection within
  2 seconds (`read_to_end` finishes; any bytes read are whole
  keep-alives).

**Checkpoint**: `cargo test` passes; quickstart scenarios 2, 4 and 5 can
be checked

---

## Phase 5: Polish & Cross-Cutting Concerns

**Purpose**: docs and final validation

- [X] T011 [P] In `README.md`, "Status" section: replace the
  "Joining is not supported yet" paragraph. A client that passes the
  checks now logs in and stays connected on "Downloading terrain...":
  the server sends keep-alives and logs when the player joins and
  leaves. Spawning, chunks and gameplay are still to come. Stay within
  80 columns.
- [X] T012 Run `cargo fmt --all`, `cargo clippy --all-targets --
  -D warnings` and `cargo test` at the repository root, and fix anything
  they report.
- [X] T013 Run quickstart scenarios 3–7 of
  `specs/006-login-keep-alive/quickstart.md` against the release build
  with a `python3 -I` driver (kept in the scratchpad, not the repo),
  including the `INFO` lines, and record the results at the end of this
  file. Scenarios 1 and 2 (a real 1.0 client) are left for the user and
  listed as open.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first (only the play tests need it)
- **Foundational (Phase 2)**: T002
- **US1 (Phase 3)**: needs T002; T003 ∥ T005's `acceptance`; T004 needs
  T003 and T001; T005 needs T004; T006 needs T005; T007 needs T006
- **US2 (Phase 4)**: needs US1; T008 → T009 → T010
- **Polish (Phase 5)**: needs both stories

### Within Each User Story

- Readers and encoders before the loop, the loop before the wiring
- Each story's tests pass before moving on

### Parallel Opportunities

- T003 ∥ the `acceptance` part of T005 (different crates)
- T008 can be written while US1 is being validated (different crate)
- T011 ∥ T012

---

## Parallel Example: User Story 1

```bash
Task: "T003 oxide-net: PlayPacket and read_play_packet"
Task: "T005 join.rs: acceptance() and its tests"
# then
Task: "T004 play.rs: keep-alive loop and tests"
Task: "T006 handler/mod.rs and lib.rs wiring"
Task: "T007 tests/join.rs updates"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 and 2: test-util, encoders (T001–T002)
2. Phase 3: US1 (T003–T007)
3. **Stop and validate**: quickstart scenarios 1 and 3. A real client
   staying 5 minutes also confirms research.md §3.

### Incremental Delivery

1. Encoders for the acceptance and keep-alive
2. Add US1: acceptance, `joined`, keep-alive loop (MVP)
3. Add US2: disconnect, timeout, leave reasons in the log
4. Polish: README, lint, quickstart

---

## Notes

- 13 tasks; the target is about 150 lines of non-test Rust
- Commit as `feat:`; nothing breaks for operators
- The 60-second paths are tested only with the paused clock; quickstart
  scenario 5 checks them once on a real socket
- T013 results (2026-12-05, release build on port 25599, `python3 -I`
  driver in the scratchpad):
  3. The acceptance was exactly the contract's 23 bytes
     (`01 00 00 00 01 00 00 … 00 01 80 14`); keep-alives with ids 1, 2
     and 3 arrived at 1.00, 2.00 and 3.00 s.
  4. `FF string16("bye")`: closed with no bytes, `Steve left: quit`.
     Closing the socket: `Steve left: connection lost`. `03`: closed
     with no bytes, `Steve left: unexpected packet 0x03`.
  5. A silent client was closed after 60.0 s, having received 60
     keep-alives; `Silent left: timed out`.
  6. 100 clients stayed 30 s answering keep-alives: no failures, worst
     gap between keep-alives 1.00 s.
  7. Versions 21 and 23 got "Outdated client!" and "Outdated server!";
     `""`, 17 × `x` and `"a b"` got "Invalid username"; the ping returned
     `an oxide server§0§20`.

  Logs: 105 `joined` and 105 `left` lines, worded as in
  contracts/log-output.md. Open: scenarios 1 and 2 (a real 1.0 client
  staying 5 minutes on "Downloading terrain...", then quitting), which
  also confirm research.md §3.
