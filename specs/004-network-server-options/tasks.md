---

description: "Task list for the network-server-options feature"
---

# Tasks: Network and Server Options

**Input**: Design documents from `/specs/004-network-server-options/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/config-file.md, contracts/cli.md, quickstart.md

**Tests**: included, because plan.md specifies them: unit tests in
`crates/oxide-config/src/lib.rs` and `crates/oxide/src/main.rs`, plus
updates to `crates/oxide/tests/ping.rs` and
`crates/oxide/tests/output.rs`.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2, US3)

## Path Conventions

Cargo workspace at the repository root. This feature touches:
- `crates/oxide-config/src/lib.rs` and
  `crates/oxide-config/src/default.toml`;
- `crates/oxide/src/lib.rs` and `crates/oxide/src/main.rs`;
- `crates/oxide/tests/ping.rs` and `crates/oxide/tests/output.rs`;
- `README.md`.

`crates/oxide-protocol` is not touched.

## Rules for every task

- Keep it as simple as possible: no new crates or dependencies, plain
  `String` error messages for the newtypes.
- Comments in `default.toml` follow its current style: lower case and no
  final period.
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert!`/`assert_eq!` or early
  `return`.
- Markdown stays within 80 columns (constitution I).

---

## Phase 1: Setup (Shared Infrastructure)

No setup: the feature needs no new dependencies or files.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: let `serve` take the status values, which US2 and US3 need

**⚠️ CRITICAL**: no user story work can begin until this phase is
complete

- [X] T001 Change `crates/oxide/src/lib.rs` to
  `pub async fn serve(listener: TcpListener, motd: &str, max_players:
  u32)` (research.md §4):
  - Remove the `MOTD`, `ONLINE` and `MAX_PLAYERS` constants.
  - At the start of `serve`, build
    `let status: Arc<[u8]> = status(motd, 0, max_players).into();`
    (with `use std::sync::Arc`; rename the `oxide_protocol::status`
    import if needed to avoid the name clash, e.g. `use
    oxide_protocol::status as encode_status`).
  - Clone the `Arc` into each spawned task, and pass it to `handle`,
    which takes `status: &[u8]` and writes it for a ping.

  In `crates/oxide/src/main.rs`, call
  `oxide::serve(listener, "an oxide server", 20)` for now. In
  `crates/oxide/tests/ping.rs`, make `start()` call
  `oxide::serve(listener, "an oxide server", 20)`. Run `cargo test`;
  every test passes unchanged.

**Checkpoint**: behaviour is identical, and the status values now come
from the caller

---

## Phase 3: User Story 1 - `[network]` table (Priority: P1) 🎯 MVP

**Goal**: `address` and `port` live in `[network]`; old `[server]` keys
fail with the unknown-key error

**Independent Test**: the created `config.toml` has `[network]` with
`address` and `port`; `network.port = 25570` is used; a file with
`[server]\nport = 25565` exits with code 1 and an `ERROR` naming the
unknown field `port`

### Implementation for User Story 1

- [X] T002 [US1] In `crates/oxide-config/src/lib.rs` (research.md §3):
  - Rename the current `Server` struct to `Network`, keeping its fields,
    derives, serde attributes and `Default`, and update its doc to
    "The `[network]` table.".
  - Add a new, for now empty, `#[derive(Debug, Clone, PartialEq, Eq,
    Default, Deserialize)] #[serde(default, deny_unknown_fields)] pub
    struct Server {}` with the doc "The `[server]` table.". US2 and US3
    fill it.
  - Make `Config` hold `pub server: Server, pub network: Network, pub
    logging: Logging`, in that order.

  In `crates/oxide-config/src/default.toml`, rename the `[server]` header
  to `[network]` and leave the address and port lines unchanged.

  Update the tests:
  - every test string that sets `address` or `port` under `[server]`
    now uses `[network]`, including `missing_keys_fall_back`,
    `invalid_files_are_rejected`,
    `level_defaults_to_info_without_table`, and the `load_*` tests;
  - `config.server.address`/`.port` becomes `config.network.*`, and
    `Server::default()` becomes `Network::default()`;
  - add `old_server_keys_are_rejected`, asserting that
    `parse("[server]\naddress = \"0.0.0.0\"")` and
    `parse("[server]\nport = 25565")` are `Err` and that the error
    message contains `unknown field` (FR-002).

  Run `cargo test -p oxide-config`.
- [X] T003 [US1] In `crates/oxide/src/main.rs`, replace
  `config.server.address` and `config.server.port` with
  `config.network.address` and `config.network.port` (the flag merge and
  the `SocketAddr`). Update the `--address` and `--port` doc comments to
  say they override `network.address` and `network.port`. In
  `crates/oxide/tests/output.rs`, change the config written by
  `config_error_is_logged_on_stdout` to `[network]\nport = 0`. Run
  `cargo test`.

**Checkpoint**: US1 works on its own, as the MVP

---

## Phase 4: User Story 2 - Custom message of the day (Priority: P2)

**Goal**: `server.motd` and `--motd` set the server-list description

**Independent Test**: `server.motd = "Survival — season 2"` → a raw ping
returns `Survival — season 2§0§20`; `--motd "a§b"` exits with code 2

### Implementation for User Story 2

- [X] T004 [US2] In `crates/oxide-config/src/lib.rs` add
  `#[derive(Debug, Clone, PartialEq, Eq, Deserialize)] #[serde(try_from
  = "String")] pub struct Motd(String);` (research.md §2):
  - `impl TryFrom<String> for Motd` with `type Error = String`, enforcing
    the data-model rule "At most 64 characters counted as UTF-16 code
    units; must not contain `§` or any control character (line breaks,
    tabs, …); may be empty". Its checks, in order:
    1. `s.encode_utf16().count() > 64` gives
       `"motd is longer than 64 characters"`;
    2. `s.contains('§')` gives `"motd must not contain '§'"`;
    3. `s.chars().any(char::is_control)` gives
       `"motd must not contain control characters"`.
  - `impl FromStr for Motd` (`type Err = String`) calling `try_from`.
  - `pub fn as_str(&self) -> &str`.
  - `impl Default for Motd`, returning `Motd("an oxide server".into())`.

  Add `pub motd: Motd` to `Server`; the derived `Default` still works. In
  `crates/oxide-config/src/default.toml`, add a `[server]` table above
  `[network]` with the comment line
  `# description shown in the server list (up to 64 characters, no §)`
  and `motd = "an oxide server"`, followed by a blank line.

  Tests:
  - `"".parse::<Motd>()`, `"Survival — season 2".parse::<Motd>()` and a
    64-character ASCII string are `Ok`;
  - `"a§b"`, `"line\nbreak"`, `"tab\there"`, a 65-character ASCII string
    and `"😀".repeat(33)` (66 UTF-16 units) are `Err`;
  - `parse("[server]\nmotd = \"Hi\"")` gives `config.server.motd.as_str()
    == "Hi"`;
  - add `[server]\nmotd = "a§b"` and `[server]\nmotd = "x\ny"` (a TOML
    `\n` escape) to `invalid_files_are_rejected`.

  `default_file_matches_defaults` must still pass.
- [X] T005 [US2] In `crates/oxide/src/main.rs` add a `Cli` field
  `/// Description shown in the server list (overrides server.motd).`
  `#[arg(long)] motd: Option<oxide_config::Motd>`. Merge it with
  `if let Some(motd) = cli.motd { config.server.motd = motd; }`, and call
  `oxide::serve(listener, config.server.motd.as_str(), 20)`. Add `Cli`
  tests: `["--motd", "Testing"]` gives `Some`, and add
  `["--motd", "a§b"]` to `invalid_flags_are_rejected`.
- [X] T006 [P] [US2] In `crates/oxide/tests/ping.rs`, give `start` the
  parameters `motd: &str, max_players: u32` and pass them to `serve`.
  Update the existing calls to `start("an oxide server", 20)`. Add
  `#[tokio::test] async fn ping_uses_custom_motd()`: start with
  `("Survival — season 2", 20)`, ping, and assert that the reply equals
  `oxide_protocol::status("Survival — season 2", 0, 20)`. Run
  `cargo test`.

**Checkpoint**: US1 and US2 both work

---

## Phase 5: User Story 3 - Custom player limit (Priority: P3)

**Goal**: `server.max_players` and `--max-players` set the maximum shown
in the list

**Independent Test**: `server.max_players = 50` → a raw ping returns
`…§0§50`; `--max-players 0` exits with code 2

### Implementation for User Story 3

- [X] T007 [US3] In `crates/oxide-config/src/lib.rs` add
  `#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
  #[serde(try_from = "u32")] pub struct MaxPlayers(u32);`
  (research.md §2):
  - `impl TryFrom<u32> for MaxPlayers` (`type Error = String`),
    enforcing the data-model rule "From 1 to 2147483647". Outside that
    range it returns `"max_players must be between 1 and 2147483647"`.
  - `impl FromStr for MaxPlayers` (`type Err = String`): parse a `u32`,
    mapping a parse error to the same message, then `try_from`.
  - `pub fn get(self) -> u32`.
  - `impl Default for MaxPlayers`, returning `MaxPlayers(20)`.

  Add `pub max_players: MaxPlayers` to `Server`. In
  `crates/oxide-config/src/default.toml`, add after the `motd` line a
  blank line, the comment
  `# maximum player count shown in the server list (1-2147483647)` and
  `max_players = 20`.

  Tests:
  - `1`, `20` and `2147483647` parse; `0`, `2147483648`, `-5` and `abc`
    do not;
  - add `[server]\nmax_players = 0`, `[server]\nmax_players = -5`,
    `[server]\nmax_players = 2147483648` and
    `[server]\nmax_players = "20"` to `invalid_files_are_rejected`;
  - add `worst_case_status_fits_client_limit` (research.md §1): build
    `format!("{}§0§{}", "x".repeat(64), 2147483647u32)` and assert that
    its `encode_utf16().count()` is at most 100. A comment explains that
    100 is the assumed 1.0 client limit.
- [X] T008 [US3] In `crates/oxide/src/main.rs` add a `Cli` field
  `/// Maximum player count shown in the server list (overrides
  server.max_players).` `#[arg(long)] max_players:
  Option<oxide_config::MaxPlayers>`. Merge it like `motd`, and call
  `oxide::serve(listener, config.server.motd.as_str(),
  config.server.max_players.get())`. Add `Cli` tests:
  `["--max-players", "100"]` gives `Some`, and add
  `["--max-players", "0"]` and `["--max-players", "abc"]` to
  `invalid_flags_are_rejected`.
- [X] T009 [P] [US3] In `crates/oxide/tests/ping.rs` add
  `#[tokio::test] async fn ping_uses_custom_max_players()`: start with
  `("an oxide server", 50)`, and assert that the reply equals
  `oxide_protocol::status("an oxide server", 0, 50)`. Run `cargo test`.

**Checkpoint**: all three stories work

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: docs and final validation

- [X] T010 [P] In `README.md`, "Configuration" section:
  - replace the usage line with the one from contracts/cli.md (wrapped
    over two lines);
  - copy the default file block from
    `crates/oxide-config/src/default.toml`;
  - say that `--address`, `--port`, `--motd`, `--max-players` and
    `--log-level` override the file;
  - add a sentence on the MOTD rules (up to 64 characters, no `§`, no
    control characters).

  Stay within 80 columns.
- [X] T011 Run `cargo fmt --all`, `cargo clippy --all-targets --
  -D warnings` and `cargo test` at the repository root, and fix anything
  they report
- [X] T012 Run quickstart scenarios 1–5, 7 and 8 of
  `specs/004-network-server-options/quickstart.md` against the release
  build, using a `python3 -I` driver, and record the results at the end
  of this file. Scenario 6 (a real 1.0 client at the limits) is left for
  the user and listed as open.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Foundational (Phase 2)**: T001 first
- **US1 (Phase 3)**: needs T001; T002 → T003
- **US2 (Phase 4)**: needs US1 (the new `Server` struct and the
  `default.toml` layout); T004 → T005. T006 can run alongside T004 and
  T005, since it is a different file and only depends on T001.
- **US3 (Phase 5)**: needs US2 (it extends `Server`, `Cli` and the
  `serve` call); T007 → T008. T009 needs T006's `start` signature.
- **Polish (Phase 6)**: needs all stories

### Within Each User Story

- `oxide-config` changes come before `main.rs` wiring
- Tests are written in the same task as the code they cover, and run
  before moving on

### Parallel Opportunities

- T006 ∥ T004/T005 (ping test vs config and main)
- T009 ∥ T007/T008
- T010 ∥ T011

---

## Parallel Example: User Story 2

```bash
Task: "T004 Motd newtype + server.motd + tests in
       crates/oxide-config/src/lib.rs and default.toml"
Task: "T006 start(motd, max) + ping_uses_custom_motd in
       crates/oxide/tests/ping.rs"
# then
Task: "T005 --motd + serve(motd) in crates/oxide/src/main.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 2: Foundational (T001)
2. Phase 3: US1 (T002–T003)
3. **Stop and validate**: quickstart scenarios 1–3

### Incremental Delivery

1. Foundational: `serve` takes the status values
2. Add US1: `[network]` (MVP; old configs break here)
3. Add US2: MOTD
4. Add US3: max players
5. Polish: README, lint, quickstart

---

## Notes

- 12 tasks; the target is about 60 lines of non-test Rust
- Commit as `feat!:` with a `BREAKING CHANGE:` footer (research.md §6)
- Features 001–003 are still uncommitted
- T012 results (2026-12-05, release build, `python3 -I` driver):
  1. The created file matches the contract layout (`[server]`,
     `[network]`, `[logging]`). The server listened on
     `127.0.0.1:25565`, and a raw ping returned `an oxide server§0§20`.
  2. `[server]\nport = 25565` exited with code 1 and one `ERROR` with
     line and column and
     "unknown field `port`, expected `motd` or `max_players`".
  3. `network.port = 25570` was used, and `--port 25571` overrode it.
  4. A MOTD in the file gave `Survival — season 2§0§20`; `--motd
     Testing` gave `Testing§0§20`, and the file was unchanged.
  5. `max_players = 50` gave `…§0§50`; `--max-players 100` gave
     `…§0§100`, and the file was unchanged.
  6. Server side: a 64-character MOTD with `max_players = 2147483647`
     produces a 77-character reply. The user checked it with a real 1.0
     client on 2026-12-05, and the entry showed correctly.
  7. All 10 invalid file examples exited with code 1 and an `ERROR`
     line, with empty stderr. `-5` and `"20"` show serde's
     `expected u32` (the snippet shows the `max_players` line). `--motd
     a§b`, `--max-players 0` and `--max-players abc` exited with code 2
     and the rule that was broken.
  8. A join still gets `Joining is not supported yet`; at `debug`, the
     lines are `ping answered` and `join refused` in the `conn` span.
