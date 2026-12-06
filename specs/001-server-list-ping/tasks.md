---

description: "Task list for the server-list-ping feature"
---

# Tasks: Server List Ping

**Input**: Design documents from `/specs/001-server-list-ping/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/protocol.md, quickstart.md

**Tests**: included, because plan.md specifies them: unit tests that pin
exact packet bytes in `oxide-protocol`, and integration tests in
`crates/oxide/tests/ping.rs`.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2)

## Path Conventions

Cargo workspace at the repository root. Crates live in `crates/`:
`crates/oxide-protocol` (pure library, no dependencies) and
`crates/oxide` (binary plus a small `lib.rs`). See plan.md, "Project
Structure".

## Rules for every task

- Keep it as simple as possible: no traits, builders, error crates or
  config. Use plain functions and `std::io::Result`.
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert_eq!` or early `return`.
- The old single-crate files (`src/*.rs`, the old `Cargo.toml`,
  `Cargo.lock` and `README.md`) are already deleted in the working tree.
  Do not restore them; create new files.
- `.gitignore` already ignores `/target`; leave it alone.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: create the workspace and the two empty crates

- [X] T001 Create the workspace manifest `Cargo.toml` at the repository
  root: `[workspace]` with `members = ["crates/*"]`, `resolver = "3"`;
  `[workspace.package]` with `version = "0.1.0"`, `edition = "2024"`,
  `rust-version = "1.100"`, `license = "MIT"`; and
  `[workspace.dependencies]` with
  `tokio = { version = "1", features = ["rt-multi-thread", "macros",
  "net", "io-util", "time"] }` and
  `oxide-protocol = { path = "crates/oxide-protocol" }`
- [X] T002 [P] Create the `oxide-protocol` crate:
  `crates/oxide-protocol/Cargo.toml` (name `oxide-protocol`, all package
  fields `.workspace = true`, no dependencies) and
  `crates/oxide-protocol/src/lib.rs` with a `//!` doc line saying it is
  the Minecraft 1.0 (protocol 22) wire format
- [X] T003 [P] Create the `oxide` crate: `crates/oxide/Cargo.toml` (name
  `oxide`, package fields `.workspace = true`, dependencies
  `oxide-protocol.workspace = true` and `tokio.workspace = true`), an
  empty `crates/oxide/src/lib.rs` with a `//!` doc line, and
  `crates/oxide/src/main.rs` with an empty `fn main() {}`; then run
  `cargo build` to check that the workspace builds and creates
  `Cargo.lock`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: the kick packet encoder and the connection loop that both
stories use

**⚠️ CRITICAL**: no user story work can begin until this phase is
complete

- [X] T004 [P] In `crates/oxide-protocol/src/lib.rs` add
  `pub const SERVER_LIST_PING: u8 = 0xFE;`, `pub const KICK: u8 = 0xFF;`,
  a private `fn write_string16(buf: &mut Vec<u8>, s: &str)` (big-endian
  `u16` count of UTF-16 code units, then UTF-16BE units, per
  contracts/protocol.md "Types") and `pub fn kick(reason: &str) ->
  Vec<u8>` (`0xFF` then string16 reason). Add a `#[cfg(test)]` unit test
  showing that `kick("Hi")` is
  `[0xFF, 0x00, 0x02, 0x00, 0x48, 0x00, 0x69]` and that `kick("§")`
  encodes `§` as the single unit `0x00A7`
- [X] T005 [P] In `crates/oxide/src/lib.rs` add
  `pub async fn serve(listener: tokio::net::TcpListener)`: loop on
  `accept()` (on error `eprintln!` and continue), and `tokio::spawn` one
  task per connection that calls a private
  `async fn handle(mut stream: TcpStream) -> std::io::Result<()>` and
  `eprintln!`s `"{peer}: {error}"` if it returns an error. `handle`
  reads the first byte with
  `tokio::time::timeout(Duration::from_secs(5), stream.read_u8())`;
  a timeout becomes an `io::ErrorKind::TimedOut` error. For now `handle`
  ignores the byte and returns `Ok(())`, which drops and closes the
  stream. Per research.md §5, errors never leave the task (FR-005,
  FR-006)
- [X] T006 In `crates/oxide/src/main.rs` replace the stub with
  `#[tokio::main] async fn main() -> std::io::Result<()>`: bind
  `TcpListener` to `"127.0.0.1:25565"`; on failure `eprintln!("failed to
  bind 127.0.0.1:25565: {e}")` and return the error (non-zero exit); on
  success `println!("listening on 127.0.0.1:25565")`, then
  `oxide::serve(listener).await` (FR-001, FR-007, research.md §6)

**Checkpoint**: `cargo run` listens on 25565, and connections close after
the first byte or 5 s

---

## Phase 3: User Story 1 - See the server in the list (Priority: P1) 🎯 MVP

**Goal**: a 1.0 client's server list shows `an oxide server` and `0/20`

**Independent Test**: `printf '\xfe' | nc -q1 localhost 25565 | xxd`
prints the status bytes from contracts/protocol.md; a 1.0 client lists
the server with that MOTD and `0/20`

### Tests for User Story 1

- [X] T007 [P] [US1] Create `crates/oxide/tests/ping.rs` with a helper
  `async fn start() -> SocketAddr` that binds `TcpListener` to
  `127.0.0.1:0`, spawns `oxide::serve(listener)` and returns the local
  address. Add `#[tokio::test] async fn ping_returns_status()`: connect,
  write `[0xFE]`, `read_to_end`, and assert the bytes equal the status
  kick in contracts/protocol.md (`FF 00 14` then UTF-16BE
  `an oxide server§0§20`). Add `async fn hundred_simultaneous_pings()`:
  spawn 100 tasks doing the same, join them all and assert every reply is
  correct (SC-003)

### Implementation for User Story 1

- [X] T008 [P] [US1] In `crates/oxide-protocol/src/lib.rs` add
  `pub fn status(motd: &str, online: u32, max: u32) -> Vec<u8>`, which
  returns `kick(&format!("{motd}§{online}§{max}"))` (data-model.md: motd
  "Must not contain `§` (it is the field separator)"; add a
  `debug_assert!(!motd.contains('§'))`). Add a unit test asserting
  `status("an oxide server", 0, 20)` equals the exact 43 bytes in
  contracts/protocol.md
- [X] T009 [US1] In `crates/oxide/src/lib.rs` add the constants
  `const MOTD: &str = "an oxide server";`, `const ONLINE: u32 = 0;` and
  `const MAX_PLAYERS: u32 = 20;` (FR-003). In `handle`, when the first
  byte is `oxide_protocol::SERVER_LIST_PING`,
  `write_all(&status(MOTD, ONLINE, MAX_PLAYERS))` and return `Ok(())`
  (FR-002). Depends on T005 and T008. Run `cargo test` and check that
  T007 passes

**Checkpoint**: US1 works on its own and is the MVP

---

## Phase 4: User Story 2 - Clear message when trying to join (Priority: P2)

**Goal**: clicking "Join Server" shows `Joining is not supported yet` on
the client's disconnect screen

**Independent Test**: `printf '\x02' | nc -q1 localhost 25565 | xxd`
prints `ff` followed by the string16 `Joining is not supported yet`; a
1.0 client shows that text after clicking Join

### Tests for User Story 2

- [X] T010 [P] [US2] In `crates/oxide/tests/ping.rs` add
  `#[tokio::test] async fn join_attempt_is_kicked()`: connect, write
  `[0x02]`, `read_to_end`, and assert the bytes equal
  `oxide_protocol::kick("Joining is not supported yet")`

### Implementation for User Story 2

- [X] T011 [US2] In `crates/oxide/src/lib.rs` add
  `const JOIN_REFUSED: &str = "Joining is not supported yet";` and make
  `handle` answer every first byte other than `SERVER_LIST_PING` with
  `write_all(&kick(JOIN_REFUSED))` before returning (FR-004, FR-006,
  research.md §2; the rest of the handshake is not read). Run
  `cargo test` and check that T010 passes

**Checkpoint**: US1 and US2 both work

---

## Phase 5: Polish & Cross-Cutting Concerns

**Purpose**: edge cases, docs and final validation

- [X] T012 [P] In `crates/oxide/tests/ping.rs` add
  `#[tokio::test] async fn silent_client_is_dropped()`: open one
  connection that sends nothing; while it is open, check that a ping on a
  second connection is answered correctly (FR-005); then check that
  `read_to_end` on the silent connection returns 0 bytes within 7 s
  (wrap it in `tokio::time::timeout(Duration::from_secs(7), …)`)
- [X] T013 [P] Write a new `README.md` at the repository root, wrapped at
  80 columns (constitution I): what oxide is, that it speaks Minecraft
  1.0 (protocol 22), status "only answers the server-list ping; joining
  is not supported yet", running (`mise install`, `cargo run
  --release`, connect a 1.0 client to `localhost`), the crate layout
  (`crates/oxide-protocol`, `crates/oxide`), development (`cargo test`,
  `cargo clippy --all-targets`) and an MIT license link to `LICENSE`
- [X] T014 Run `cargo fmt --all`, `cargo clippy --all-targets -- -D
  warnings` and `cargo test` at the repository root, and fix anything
  they report
- [X] T015 Run the scripted checks in
  `specs/001-server-list-ping/quickstart.md` (ping, join, silent client,
  port in use) and record the results. Leave the manual 1.0-client
  checks for the user

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first, then T002 and T003 in parallel
- **Foundational (Phase 2)**: needs Setup. T004 and T005 in parallel,
  then T006 (after T005)
- **US1 (Phase 3)**: needs Foundational
- **US2 (Phase 4)**: needs Foundational. In theory it is independent of
  US1, but T011 edits the same `handle` function as T009, so do it after
  T009
- **Polish (Phase 5)**: needs US1 and US2

### Within Each User Story

- Write the test first (T007, T010) and check that it fails, then
  implement
- In US1, the protocol function (T008) comes before the server wiring
  (T009)

### Parallel Opportunities

- T002 ∥ T003
- T004 ∥ T005
- T007 ∥ T008 (test file vs protocol crate)
- T010 can be written during US1, since it is a separate test function
- T012 ∥ T013

---

## Parallel Example: User Story 1

```bash
Task: "T007 integration tests ping_returns_status and
       hundred_simultaneous_pings in crates/oxide/tests/ping.rs"
Task: "T008 status() and its byte test in crates/oxide-protocol/src/lib.rs"
# then
Task: "T009 dispatch 0xFE to status() in crates/oxide/src/lib.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1: Setup (T001–T003)
2. Phase 2: Foundational (T004–T006)
3. Phase 3: US1 (T007–T009)
4. **Stop and validate**: `cargo test`, then refresh a 1.0 client's server
   list

### Incremental Delivery

1. Setup + Foundational: the server accepts and closes connections
2. Add US1: the server list shows the server (MVP)
3. Add US2: join attempts get a readable message
4. Polish: edge-case test, README, lint, quickstart

---

## Notes

- 15 tasks; the target is about 100 lines of non-test Rust
- Commit with Conventional Commits, e.g.
  `feat: answer the 1.0 server list ping`
- Stop at any checkpoint to validate on its own
- T015 results (2026-12-04, release build, Python sockets since `nc` is
  not installed): ping returned the 43 status bytes
  (`an oxide server§0§20`); `0x02` returned the kick
  `Joining is not supported yet`; a silent client was closed after 5.0 s
  while a concurrent ping was answered; a second instance exited with
  `failed to bind 127.0.0.1:25565: Address already in use` (exit 1). The
  manual 1.0-client checks are still open
