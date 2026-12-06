---

description: "Task list for the join-handshake feature"
---

# Tasks: Join Handshake

**Input**: Design documents from `/specs/005-join-handshake/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/protocol.md, contracts/log-output.md, quickstart.md

**Tests**: included, because plan.md specifies them: unit tests in
`crates/oxide-protocol/src/lib.rs`, a new
`crates/oxide/tests/join.rs`, and one change in
`crates/oxide/tests/ping.rs`.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2, US3)

## Path Conventions

Cargo workspace at the repository root. This feature touches:
- `crates/oxide-protocol/src/lib.rs`;
- `crates/oxide/src/lib.rs` and a new `crates/oxide/src/join.rs`;
- `crates/oxide/tests/ping.rs` and a new `crates/oxide/tests/join.rs`;
- `README.md`.

`crates/oxide-config` and `crates/oxide/src/main.rs` are not touched.

## Rules for every task

- Keep it as simple as possible: no new crates or dependencies.
  `oxide-protocol` stays free of I/O and dependencies.
- All integers on the wire are big-endian; `string16` is a `u16` count of
  UTF-16 code units followed by the UTF-16BE units (research.md §1).
- Never allocate from an untrusted length before checking it
  (research.md §4).
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert!`/`assert_eq!` or early
  `return`.
- Log wording follows contracts/log-output.md exactly.
- Markdown stays within 80 columns (constitution I).

---

## Phase 1: Setup (Shared Infrastructure)

No setup: the feature needs no new dependencies.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: the protocol pieces every story uses

**⚠️ CRITICAL**: no user story work can begin until this phase is
complete

- [X] T001 In `crates/oxide-protocol/src/lib.rs` (research.md §1–2):
  - Add `pub const LOGIN: u8 = 0x01;`, `pub const HANDSHAKE: u8 = 0x02;`,
    `pub const PROTOCOL_VERSION: i32 = 22;` and
    `pub const MAX_USERNAME_LEN: u16 = 16;`, each with a one-line doc.
  - Add `pub fn handshake_offline() -> Vec<u8>`: `HANDSHAKE` followed by
    `string16("-")`, documented as "`-` tells the client not to
    authenticate".
  - Add `pub fn is_valid_username(name: &str) -> bool`: "1 to 16
    characters long and contain only ASCII letters, digits and
    underscores" (`!name.is_empty() && name.len() <= 16 &&
    name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')`).
  - Unit tests: `handshake_offline()` is exactly
    `[0x02, 0x00, 0x01, 0x00, 0x2D]`; `is_valid_username` accepts
    `"Steve"`, `"a"`, `"Notch_99"` and a 16-character name, and rejects
    `""`, a 17-character name, `"a b"`, `"Stève"`, `"a;b"` and
    `"a\nb"`.

**Checkpoint**: `cargo test -p oxide-protocol` passes

---

## Phase 3: User Story 1 - Through the handshake (Priority: P1) 🎯 MVP

**Goal**: a handshake gets the offline reply, and a valid login request
gets "Joining is not supported yet" with one `INFO` line

**Independent Test**: a scripted client sends handshake `Steve` and gets
`02 00 01 00 2D`, then sends a login request with version 22 and `Steve`
and gets the kick "Joining is not supported yet"

### Implementation for User Story 1

- [X] T002 [US1] Create `crates/oxide/src/join.rs` (research.md §1, §4,
  §5, §7, §8) with `pub(crate) async fn run(stream: &mut TcpStream) ->
  io::Result<&'static str>`, called after the `0x02` byte was read:
  - A private `async fn read_name(stream) -> io::Result<Option<String>>`:
    read the `u16` length; if it is 0 or above `MAX_USERNAME_LEN`,
    return `Ok(None)` without reading more; otherwise `read_exact`
    `2 × len` bytes into a buffer, decode the big-endian units with
    `String::from_utf16` (a decode failure is
    `io::ErrorKind::InvalidData`) and return `Some`.
  - Handshake: `crate::timed(read_name(stream))`. On `None`, write
    `kick("Invalid username")`, log `tracing::debug!("invalid
    username")` and return `Ok("join refused")`. Otherwise write
    `handshake_offline()` and log `debug!("handshake from {name}")`.
  - Login request, all in one `crate::timed(async { … })` block: read
    the packet id; if it is not `LOGIN`, return an `InvalidData` error
    "unexpected packet 0x{id:02X} after handshake". Then read the
    `i32` version and `read_name`; when the name is `Some`, also
    `read_exact` the 16 placeholder bytes into `[0u8; 16]`.
  - For now (US1), always reply `kick("Joining is not supported yet")`
    and log `tracing::info!("{name} tried to join: joining is not
    supported yet")`; US2 and US3 add the checks before it. Return
    `Ok("join refused")`.
- [X] T003 [US1] In `crates/oxide/src/lib.rs`:
  - Add `mod join;` and import `HANDSHAKE`.
  - Add `pub(crate) async fn timed<T>(f: impl Future<Output =
    io::Result<T>>) -> io::Result<T>` that applies `READ_TIMEOUT` and
    maps the elapsed error to `io::ErrorKind::TimedOut`; use it for the
    first-byte read too.
  - In `handle`, after the ping branch, add
    `if id == HANDSHAKE { return join::run(&mut stream).await; }`. Every
    other first byte keeps the "Joining is not supported yet" kick
    (FR-010).
- [X] T004 [P] [US1] In `crates/oxide/tests/ping.rs`, change
  `join_attempt_is_kicked` to send `0x01` instead of `0x02`
  (research.md §6); the expected kick is unchanged.
- [X] T005 [P] [US1] Create `crates/oxide/tests/join.rs`:
  - Helpers: `start()` (bind `127.0.0.1:0`, spawn
    `oxide::serve(listener, "an oxide server", 20)`);
    `string16(s) -> Vec<u8>`; `handshake(name) -> Vec<u8>`
    (`0x02` + `string16`); `login(version: i32, name) -> Vec<u8>`
    (`0x01` + version + `string16` + 16 zero bytes);
    `kick(reason) -> Vec<u8>` built with `oxide_protocol::kick`.
  - `handshake_gets_offline_reply`: send `handshake("Steve")`, read 5
    bytes, compare with `oxide_protocol::handshake_offline()`.
  - `valid_login_is_told_not_supported`: send the handshake, read the
    reply, send `login(22, "Steve")`, read to end, compare with
    `kick("Joining is not supported yet")`.
  - `unexpected_packet_after_handshake_is_dropped`: after the reply,
    send `0xFF`; reading to end returns nothing more.
  - `silent_client_after_handshake_is_dropped`: after the reply, send
    nothing; the read to end returns no bytes within 7 seconds.
  - `hundred_parallel_joins`: 100 tasks do the happy path at once; all
    get the kick within 2 seconds (SC-003).

**Checkpoint**: `cargo test` passes; quickstart scenarios 1, 2, 5, 6 and
7 can be checked

---

## Phase 4: User Story 2 - Wrong-version clients are told why (Priority: P2)

**Goal**: version 21 gets "Outdated client!", 23 gets "Outdated server!"

**Independent Test**: login requests with versions 21 and 23 get those
two kicks

### Implementation for User Story 2

- [X] T006 [US2] In `crates/oxide/src/join.rs`, before the US1 reply,
  compare the version with `PROTOCOL_VERSION`:
  - below → `kick("Outdated client!")` and
    `info!("{name} refused: outdated client (protocol {version})")`;
  - above → `kick("Outdated server!")` and
    `info!("{name} refused: outdated server (protocol {version})")`.

  Here `name` is the handshake's. The version check runs before any
  username check (FR-007).
- [X] T007 [P] [US2] In `crates/oxide/tests/join.rs`, add
  `older_client_is_outdated` (version 21 → "Outdated client!") and
  `newer_client_is_outdated` (version 23 → "Outdated server!").

**Checkpoint**: quickstart scenario 3 passes

---

## Phase 5: User Story 3 - Invalid usernames are refused (Priority: P3)

**Goal**: names a vanilla client cannot have get "Invalid username"

**Independent Test**: handshakes with `""`, 17 characters and `"a b"`,
and a handshake `Steve` followed by login `Alex`, all get "Invalid
username"

### Implementation for User Story 3

- [X] T008 [US3] In `crates/oxide/src/join.rs`:
  - In the handshake, treat a name that fails `is_valid_username` like
    `None` (kick "Invalid username", no handshake reply).
  - After the version check, if the login name is `None`, kick
    "Invalid username" and log
    `info!("{name} refused: invalid login name")`; if it differs from
    the handshake's (exact comparison), kick "Invalid username" and log
    `info!("{name} refused: login name {login:?} differs from
    handshake")`.
- [X] T009 [P] [US3] In `crates/oxide/tests/join.rs`, add
  `invalid_handshake_names_are_refused` (for `""`, `"x".repeat(17)`
  and `"a b"`: the whole reply is `kick("Invalid username")`, with no
  handshake reply before it) and `different_login_name_is_refused`
  (handshake `Steve`, login `Alex` → "Invalid username").

**Checkpoint**: quickstart scenario 4 passes

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: docs and final validation

- [X] T010 [P] In `README.md`, "Status" section: say that a 1.0 client
  now gets through the offline handshake and the login check (protocol
  version and username) and is then disconnected with "Joining is not
  supported yet"; wrong versions get "Outdated client!" or "Outdated
  server!". Stay within 80 columns.
- [X] T011 Run `cargo fmt --all`, `cargo clippy --all-targets --
  -D warnings` and `cargo test` at the repository root, and fix anything
  they report
- [X] T012 Run quickstart scenarios 2–7 of
  `specs/005-join-handshake/quickstart.md` against the release build,
  using a `python3 -I` driver, including the `INFO` lines, and record
  the results at the end of this file. Scenario 1 (a real 1.0 client)
  is left for the user and listed as open.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Foundational (Phase 2)**: T001 first
- **US1 (Phase 3)**: needs T001; T002 → T003. T004 and T005 can be
  written alongside, but T005's tests pass only after T003.
- **US2 (Phase 4)**: needs US1; T006, with T007 alongside
- **US3 (Phase 5)**: needs US1 (and comes after T006 in the same file);
  T008, with T009 alongside
- **Polish (Phase 6)**: needs all stories

### Within Each User Story

- `join.rs` changes come before the tests that exercise them pass
- Tests run before moving to the next story

### Parallel Opportunities

- T004 ∥ T005 ∥ T002/T003 (different files)
- T007 ∥ T006, T009 ∥ T008
- T010 ∥ T011

---

## Parallel Example: User Story 1

```bash
Task: "T002 join.rs: read_name, handshake, login request"
Task: "T004 ping.rs: join_attempt_is_kicked sends 0x01"
Task: "T005 tests/join.rs: helpers and US1 tests"
# then
Task: "T003 lib.rs: mod join, timed(), route 0x02"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 2: Foundational (T001)
2. Phase 3: US1 (T002–T005)
3. **Stop and validate**: quickstart scenarios 1 and 2

### Incremental Delivery

1. Foundational: protocol constants, offline reply, username rule
2. Add US1: handshake and login read (MVP)
3. Add US2: version messages
4. Add US3: username checks
5. Polish: README, lint, quickstart

---

## Notes

- 12 tasks; the target is about 100 lines of non-test Rust
- Changed during implementation (2026-12-05), at the user's request:
  `read_name` and `read_login` from T002 moved to a new crate,
  `crates/oxide-net` (`read_username`, `read_login_request`, generic over
  `AsyncRead`, with 6 unit tests); `join.rs` keeps the flow. The
  workspace `tokio` entry no longer sets features; each crate lists its
  own. Also, a too-long name is now read and discarded before the kick,
  because closing with unread input reset the connection and lost the
  kick (caught by `invalid_handshake_names_are_refused`).
- Also at the user's request: every packet ID moved to
  `crates/oxide-protocol/src/id.rs` and is used as `id::LOGIN`,
  `id::HANDSHAKE`, `id::SERVER_LIST_PING` and `id::KICK`.
- Also at the user's request: connection handling moved to
  `crates/oxide/src/handler/` (`mod.rs` with `handle`, `timed` and the
  constants; `join.rs` with the join flow). `lib.rs` keeps only `serve`.
- Commit as `feat:`; nothing breaks for operators
- The silent-client test waits for the 5-second timeout, like the one in
  `ping.rs`
- T012 results (2026-12-05, release build, `python3 -I` driver, run
  again after the `oxide-net` and `id.rs` refactors with the same
  results):
  1. The user joined with a real 1.0 client on 2026-12-05: the server
     logged one `INFO` line, `<name> tried to join: joining is not
     supported yet`, and the client was disconnected.
  2. Handshake `Steve` got `02 00 01 00 2d`; login 22 got "Joining is
     not supported yet".
  3. Version 21 got "Outdated client!" and 23 "Outdated server!".
  4. Handshakes `""`, 17 × `x` and `"a b"` each got only "Invalid
     username"; handshake `Steve` then login `Alex` got the same.
  5. Silent after the handshake: closed after 5.0 s with no bytes.
     `0xFF` after the handshake: closed with no bytes. At `debug`:
     `dropped: timed out` and
     `dropped: unexpected packet 0xFF after handshake`.
  6. 100 parallel joins: 100/100 got the kick in 0.03 s.
  7. The ping still returns `an oxide server§0§20`; a first byte `0x01`
     still gets "Joining is not supported yet".

  Logs: 104 `INFO` lines, one per login request read (4 + 100), worded
  as in contracts/log-output.md, e.g.
  `Steve refused: login name "Alex" differs from handshake`. Invalid
  handshake names log only `debug` `invalid username`.
