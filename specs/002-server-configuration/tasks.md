---

description: "Task list for the server-configuration feature"
---

# Tasks: Server Configuration

**Input**: Design documents from `/specs/002-server-configuration/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/cli.md, contracts/config-file.md, quickstart.md

**Tests**: included, because plan.md specifies them: unit tests in
`crates/oxide-config/src/lib.rs` and in `crates/oxide/src/main.rs`. The
existing `crates/oxide/tests/ping.rs` stays unchanged and must keep
passing.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2, US3)

## Path Conventions

Cargo workspace at the repository root, crates in `crates/`. This feature
adds `crates/oxide-config` and edits `crates/oxide/src/main.rs`.
`crates/oxide-protocol` and `crates/oxide/src/lib.rs` are not touched.

## Rules for every task

- Keep it as simple as possible: plain functions, `std::io::Error` with a
  message for errors (`io::Error::new(kind, format!(…))`), no error
  crates, no traits, no builders.
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert_eq!`/`assert!` or early
  `return`.
- Markdown stays within 80 columns (constitution I).

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: add the dependencies and the empty `oxide-config` crate

- [X] T001 In the root `Cargo.toml`, add these to
  `[workspace.dependencies]`:
  `oxide-config = { path = "crates/oxide-config" }`,
  `serde = { version = "1", features = ["derive"] }`, `toml = "1"`,
  `clap = { version = "4", features = ["derive"] }` and
  `tempfile = "3"`
- [X] T002 [P] Create `crates/oxide-config/Cargo.toml` (name
  `oxide-config`, package fields `.workspace = true` like
  `crates/oxide-protocol/Cargo.toml`; `[dependencies]`
  `serde.workspace = true`, `toml.workspace = true`;
  `[dev-dependencies]` `tempfile.workspace = true`) and
  `crates/oxide-config/src/lib.rs` with the doc line
  `//! oxide's configuration file, config.toml.`
- [X] T003 [P] In `crates/oxide/Cargo.toml` add
  `oxide-config.workspace = true` and `clap.workspace = true` to
  `[dependencies]`, then run `cargo build` to check that the workspace
  builds

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: one clean error line and exit code 1 for every startup error

**⚠️ CRITICAL**: no user story work can begin until this phase is
complete

- [X] T004 Restructure `crates/oxide/src/main.rs` (research.md §6):
  - `#[tokio::main] async fn main() -> std::process::ExitCode` calls
    `run().await`.
  - On `Err(e)`, `main` prints `eprintln!("error: {e}")` and returns
    `ExitCode::FAILURE`; otherwise it returns `ExitCode::SUCCESS`.
  - `async fn run() -> std::io::Result<()>` holds the current logic.
    The bind error becomes
    `io::Error::new(e.kind(), format!("failed to bind {addr}: {e}"))`,
    so it prints once, without the `Error: Os {…}` debug line.
  - The address is still the constant `127.0.0.1:25565`.

  Check with `cargo test` (the ping tests still pass).

**Checkpoint**: `oxide` behaves as before; a port in use prints exactly
one `error: failed to bind 127.0.0.1:25565: …` line and exits 1

---

## Phase 3: User Story 1 - First start creates a config (Priority: P1) 🎯 MVP

**Goal**: `./config.toml` is created with commented defaults, read on
every start, validated, and used for the bind address

**Independent Test**: run `oxide` in an empty folder. It prints
`created ./config.toml` and `listening on 127.0.0.1:25565`. Set
`port = 25570` and restart: it listens on 25570 and the file is
unchanged. Each invalid example in contracts/config-file.md gives one
`error: ./config.toml: …` line and exit code 1.

### Implementation for User Story 1

- [X] T005 [US1] In `crates/oxide-config/src/lib.rs` define the types
  and the default file:
  - `#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
    #[serde(default, deny_unknown_fields)] pub struct Config
    { pub server: Server }`.
  - `pub struct Server { pub address: IpAddr, pub port: NonZeroU16 }`
    with the same derives and serde attributes.
  - A hand-written `Default` for both: address
    `IpAddr::V4(Ipv4Addr::LOCALHOST)` and port `25565`.
  - `pub const FILE_NAME: &str = "config.toml";`.
  - `const DEFAULT_FILE: &str` holding exactly the "Default contents"
    block of contracts/config-file.md.
  - `fn parse(text: &str) -> Result<Config, toml::de::Error>` that calls
    `toml::from_str`.

  Data-model constraints, which the types enforce:
  - `server.address`: "Must parse as an IP address; hostnames are
    rejected."
  - `server.port`: "1–65535 (`0` and larger values are rejected)."
- [X] T006 [US1] In a `#[cfg(test)] mod tests` in
  `crates/oxide-config/src/lib.rs`, add tests showing that:
  - `parse(DEFAULT_FILE)` equals `Config::default()`;
  - `parse("")` equals `Config::default()`;
  - `parse("[server]\nport = 25570")` gives port 25570 and address
    `127.0.0.1`;
  - each invalid example in contracts/config-file.md returns `Err`:
    `port = 0`, `port = 70000`, `address = "abc"`, unknown key `prot`,
    unknown table `[srever]`, and syntax error `[server`.

  Run `cargo test -p oxide-config`.
- [X] T007 [US1] In `crates/oxide-config/src/lib.rs` add
  `pub fn load(folder: &Path) -> io::Result<Config>`:
  1. `let path = folder.join(FILE_NAME);`
  2. Read it with `fs::read_to_string`. On `ErrorKind::NotFound`, write
     `DEFAULT_FILE` to `path`, `println!("created {}", path.display())`
     and use `DEFAULT_FILE` as the text. Any other read or write error
     becomes `io::Error::new(e.kind(), format!("{}: {e}", path.display()))`.
  3. Parse. On error, return `io::Error::new(ErrorKind::InvalidData,
     format!("{}: {e}", path.display()))` (research.md §4; the folder
     part comes in US2).

  Add tests that use `tempfile::tempdir()`:
  - `load` on an empty dir creates `config.toml` whose contents equal
    `DEFAULT_FILE`, and returns the defaults;
  - `load` on a dir whose `config.toml` is `[server]\nport = 25570`
    returns port 25570 and leaves the file byte-for-byte unchanged;
  - `load` on a dir whose `config.toml` is `[server]\nport = 0` returns
    an `Err` whose message starts with the file path.
- [X] T008 [US1] In `crates/oxide/src/main.rs` (`run`), replace the
  constant address: call `oxide_config::load(Path::new("."))?`, build
  `SocketAddr::new(config.server.address, config.server.port.get())`,
  bind it (keeping the `failed to bind {addr}` message) and print
  `listening on {addr}` (FR-003, FR-004, FR-010). Remove the `ADDRESS`
  constant. Check with `cargo test`.

**Checkpoint**: US1 works on its own, as the MVP

---

## Phase 4: User Story 2 - Choose the server folder (Priority: P2)

**Goal**: `oxide [FOLDER]` uses `FOLDER/config.toml`, creating the folder
with its parents if missing; the default is `.`

**Independent Test**: `oxide a/b/c` creates `a/b/c/config.toml`; running
it again reuses the file; `touch f; oxide f` prints
`error: server folder f: …` and exits 1

### Implementation for User Story 2

- [X] T009 [US2] In `crates/oxide-config/src/lib.rs`, at the start of
  `load`, call `fs::create_dir_all(folder)` and map its error to
  `io::Error::new(e.kind(), format!("server folder {}: {e}",
  folder.display()))` (FR-002). Add tempdir tests showing that:
  - `load(&dir.path().join("a/b/c"))` creates the nested folders and
    `a/b/c/config.toml`;
  - `load` on a path that is an existing regular file returns an `Err`
    whose message starts with `server folder`.
- [X] T010 [US2] In `crates/oxide/src/main.rs` add
  `#[derive(Debug, clap::Parser)] #[command(version, about = "A Minecraft
  1.0 server")] struct Cli` with
  `/// Server folder; holds config.toml. Created if missing.`
  `#[arg(default_value = ".")] folder: PathBuf`. In `run`, call
  `Cli::parse()` and pass `&cli.folder` to `oxide_config::load`. Add a
  `#[cfg(test)] mod tests` using `Cli::try_parse_from`: `["oxide"]` gives
  folder `.`; `["oxide", "servers/creative"]` gives that path (FR-001)

**Checkpoint**: US1 and US2 both work

---

## Phase 5: User Story 3 - Override settings with flags (Priority: P3)

**Goal**: `--address` and `--port` take priority over the file for one
run and never touch the file

**Independent Test**: with the file at port 25565, `oxide --port 25570`
prints `listening on 127.0.0.1:25570` and `config.toml` is unchanged;
`--port abc`, `--port 0` and `--bogus` exit 2 with usage; `--help` exits
0

### Implementation for User Story 3

- [X] T011 [US3] In `crates/oxide/src/main.rs` add to `Cli`:
  - `/// IP address to listen on (overrides server.address).`
    `#[arg(long)] address: Option<IpAddr>`;
  - `/// TCP port to listen on (overrides server.port).`
    `#[arg(long)] port: Option<NonZeroU16>`.

  In `run`, after `load`, apply the flags (research.md §5, FR-008):
  `if let Some(address) = cli.address { config.server.address =
  address; }`, and the same for `port`. Nothing is written to the file.
- [X] T012 [US3] In the `tests` module of `crates/oxide/src/main.rs` add
  `try_parse_from` tests showing that:
  - `["oxide", "--port", "25570"]` gives `Some(25570)`;
  - `["oxide", "--address", "127.0.0.1"]` gives that address;
  - `["oxide", "--port", "25570", "dir"]` gives both the port and the
    folder `dir` (any order);
  - `--port abc`, `--port 0`, `--port 70000`, `--address abc` and
    `--bogus` each return `Err`.

  Run `cargo test`.

**Checkpoint**: all three stories work

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: docs and final validation

- [X] T013 [P] In `README.md` add a "Configuration" section after
  "Running", wrapped at 80 columns. It covers:
  - the usage line from contracts/cli.md;
  - that `FOLDER/config.toml` is created on first start;
  - the default file contents;
  - the priority flags > file > defaults;
  - that unknown keys and invalid values stop the server.

  Also update the "Running" text to mention the optional folder
  argument.
- [X] T014 Run `cargo fmt --all`, `cargo clippy --all-targets --
  -D warnings` and `cargo test` at the repository root, and fix anything
  they report
- [X] T015 Run scenarios 1–8 of
  `specs/002-server-configuration/quickstart.md` against the release
  build in a scratch directory (use `python3` sockets for the ping in
  scenarios 7–8), and record the results in a note at the end of this
  file

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first, then T002 and T003 in parallel
- **Foundational (Phase 2)**: T004 needs T003
- **US1 (Phase 3)**: needs Foundational; T005 → T006 → T007 → T008
- **US2 (Phase 4)**: needs US1 (it extends `load` and `run` from US1)
- **US3 (Phase 5)**: needs US2 (it extends `Cli` from T010)
- **Polish (Phase 6)**: needs all stories

The stories are delivered one after another. Each adds a slice that can
be tested on its own on top of the previous one. Because they edit the
same two files, running them in parallel would only create conflicts.

### Within Each User Story

- `oxide-config` changes come before `main.rs` wiring
- Write the tests in the same task as the code they cover, and run them
  before moving on

### Parallel Opportunities

- T002 ∥ T003 (different crates)
- T013 (README) can be written in parallel with T014 once US3 is done
- US2's T009 (`oxide-config`) and T010 (`main.rs`) touch different
  files and can run in parallel once US1 is done

---

## Parallel Example: User Story 2

```bash
Task: "T009 create_dir_all + folder error + tests in
       crates/oxide-config/src/lib.rs"
Task: "T010 Cli { folder } + parse tests in crates/oxide/src/main.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1: Setup (T001–T003)
2. Phase 2: Foundational (T004)
3. Phase 3: US1 (T005–T008)
4. **Stop and validate**: quickstart scenarios 1–3

### Incremental Delivery

1. Setup + Foundational: clean errors
2. Add US1: `./config.toml` (MVP)
3. Add US2: the server folder argument
4. Add US3: flag overrides
5. Polish: README, lint, quickstart

---

## Notes

- 15 tasks; the target is about 80 lines of non-test Rust
- Commit with Conventional Commits, e.g.
  `feat: add config.toml and command-line flags`
- Feature 001 is still uncommitted; commit it first so the history stays
  per-feature
- T015 results (2026-12-04, release build, Python driver):
  1. The first start printed `created ./config.toml` and
     `listening on 127.0.0.1:25565`.
  2. After editing the port to 25570, the server listened on 25570 and
     the file was unchanged.
  3. Each of the 6 invalid files gave exit code 1 and one
     `error: ./config.toml: TOML parse error at line L, column C`.
  4. `a/b/c` was created and reused; a regular file `f` gave
     `error: server folder f: File exists`, exit code 1.
  5. `--port 25571` was answered and the file was unchanged;
     `--address 127.0.0.1` kept the port from the file; a new folder with
     `--port 25572` got `port = 25565` in its file.
  6. `--port abc`, `--port 0` and `--bogus` exited with code 2; `--help`
     exited with code 0.
  7–8. Two servers on 25580 and 25581 both answered
     `an oxide server§0§20`.
  - A busy port printed one line,
    `error: failed to bind 127.0.0.1:25580: …`.
- Follow-up (2026-12-04): the default template moved from a string
  literal in `crates/oxide-config/src/lib.rs` to
  `crates/oxide-config/src/default.toml`, embedded with `include_str!`
  (research.md §3). The contents and behaviour are unchanged.
