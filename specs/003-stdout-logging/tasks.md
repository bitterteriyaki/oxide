---

description: "Task list for the stdout-logging feature"
---

# Tasks: Stdout Logging

**Input**: Design documents from `/specs/003-stdout-logging/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md,
contracts/log-output.md, contracts/config-and-cli.md, quickstart.md

**Tests**: included, because plan.md specifies them:
- unit tests in `crates/oxide-config/src/lib.rs` and
  `crates/oxide/src/main.rs`;
- a new process-level test, `crates/oxide/tests/output.rs`.

`crates/oxide/tests/ping.rs` stays unchanged and must keep passing.

**Organization**: tasks are grouped by user story so that each story can
be implemented and tested on its own.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependencies)
- **[Story]**: the user story the task belongs to (US1, US2, US3)

## Path Conventions

Cargo workspace at the repository root, crates in `crates/`. This feature
touches the following files:
- `crates/oxide-config/src/lib.rs` and
  `crates/oxide-config/src/default.toml`;
- `crates/oxide/src/lib.rs` and `crates/oxide/src/main.rs`;
- the new `crates/oxide/tests/output.rs`.

`crates/oxide-protocol` is not touched.

## Rules for every task

- Keep it as simple as possible: no wrappers around `log`, no custom
  logger type, and no new crate.
- Use `log::info!` and the other macros with the full path, or a
  `use log::{…}` at the top of the file.
- Rust style: put a blank line between a group of setup `let`s and a
  following loop, `tokio::spawn` block, `assert!`/`assert_eq!` or early
  `return`.
- Markdown stays within 80 columns (constitution I).

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: add the dependencies

- [X] T001 In the root `Cargo.toml`, add these to
  `[workspace.dependencies]`, keeping the keys sorted:
  `log = "0.4"` and
  `env_logger = { version = "0.11", default-features = false, features =
  ["humantime"] }` (research.md §1: no colour, no regex, no environment
  filter)
- [X] T002 [P] In `crates/oxide-config/Cargo.toml` add
  `clap.workspace = true` and `log.workspace = true` to `[dependencies]`
- [X] T003 [P] In `crates/oxide/Cargo.toml` add
  `env_logger.workspace = true` and `log.workspace = true` to
  `[dependencies]`, and `tempfile.workspace = true` to a new
  `[dev-dependencies]` section. Then run `cargo build`

---

## Phase 2: Foundational (Blocking Prerequisites)

There is no shared work beyond Setup. US1 sets up the logger, and US2
and US3 build on it.

---

## Phase 3: User Story 1 - Consistent output (Priority: P1) 🎯 MVP

**Goal**: every message is a `<timestamp> <LEVEL> <message>` line on
stdout, fatal errors included; nothing goes to stderr

**Independent Test**: `cargo test --test output`. By hand: start `oxide`
in an empty folder, and the `INFO created …` and `INFO listening on …`
lines appear on stdout. A broken `config.toml` gives an `ERROR` line on
stdout and exit code 1, with empty stderr.

### Tests for User Story 1

- [X] T004 [P] [US1] Create `crates/oxide/tests/output.rs`. It runs the
  real binary through
  `std::process::Command::new(env!("CARGO_BIN_EXE_oxide"))` with a
  `tempfile::tempdir()` as the folder argument. Add these helpers:
  - `fn run(args: &[&str]) -> std::process::Output`
  - `fn is_log_line(line: &str, level: &str) -> bool`, checked by hand
    with no regex. The line starts with a 24-char timestamp
    `YYYY-MM-DDTHH:MM:SS.mmmZ`: byte 4 and 7 are `-`, 10 is `T`, 13 and
    16 are `:`, 19 is `.`, 23 is `Z`, and all other bytes are ASCII
    digits. Then come `" "`, the level and `" "`.

  Tests:
  - `fatal_error_is_one_error_line_on_stdout`: pass a path that is an
    existing regular file as the folder. Assert that the exit code is 1,
    stderr is empty, and stdout has exactly one line, which passes
    `is_log_line(…, "ERROR")` and contains `server folder`.
  - `config_error_is_logged_on_stdout`: write `[server]\nport = 0` to
    `<dir>/config.toml`. Assert that the exit code is 1, stderr is empty,
    the first stdout line passes `is_log_line(…, "ERROR")` and contains
    `config.toml`, and no other stdout line passes `is_log_line` for any
    level (the TOML snippet lines are part of the same record).

### Implementation for User Story 1

- [X] T005 [US1] In `crates/oxide/src/main.rs` add
  `fn init_logging()`:
  - build with `env_logger::Builder::new()` (not `from_env`, so
    `RUST_LOG` is ignored);
  - `.target(env_logger::Target::Stdout)`;
  - `.filter_level(log::LevelFilter::Trace)`;
  - `.format(|buf, record| writeln!(buf, "{} {} {}",
    buf.timestamp_millis(), record.level(), record.args()))`, with
    `use std::io::Write`;
  - `.init()`, then `log::set_max_level(log::LevelFilter::Info)`.

  In `main`, call `init_logging()` right after `Cli::parse()` and before
  `run`. Replace `eprintln!("error: {e}")` with `log::error!("{e}")`
  (still returning `ExitCode::FAILURE`), and replace the `println!` in
  `run` with `log::info!("listening on {addr}")`. This covers FR-001,
  FR-002, FR-007 and research.md §1.
- [X] T006 [P] [US1] In `crates/oxide-config/src/lib.rs` replace
  `println!("created {}", path.display())` with
  `log::info!("created {}", path.display())`
- [X] T007 [P] [US1] In `crates/oxide/src/lib.rs` (research.md §4):
  - Change `handle` to return `io::Result<&'static str>`. It returns
    `"ping answered"` after sending the status, and `"join refused"`
    after sending the kick.
  - In `serve`, the accept error becomes
    `log::warn!("accept failed: {e}")`.
  - The spawned task matches `handle(stream).await`. `Ok(outcome)` logs
    `log::debug!("{peer}: {outcome}")`, and `Err(e)` logs
    `log::debug!("{peer}: dropped: {e}")`.
  - No `eprintln!` or `println!` is left in the crate.

  Run `cargo test` and check that T004 and `ping.rs` pass.

**Checkpoint**: US1 works on its own at a fixed `info` level, as the MVP

---

## Phase 4: User Story 2 - Verbosity in config.toml (Priority: P2)

**Goal**: `logging.level` in `config.toml` controls which lines are
printed

**Independent Test**: `level = "debug"` makes a ping log
`DEBUG <peer>: ping answered`; `level = "warn"` makes a normal start
print nothing; `level = "loud"` gives an `ERROR` line and exit code 1

### Implementation for User Story 2

- [X] T008 [US2] In `crates/oxide-config/src/lib.rs` (research.md §3,
  data-model.md):
  - Add `#[derive(Debug, Clone, Copy, PartialEq, Eq, Default,
    Deserialize, clap::ValueEnum)] #[serde(rename_all = "lowercase")]
    pub enum Level { Error, Warn, #[default] Info, Debug, Trace }`.
    Data-model constraint: "lower case; any other value (including `off`
    and upper case) is rejected".
  - Add `impl From<Level> for log::LevelFilter`, mapping each variant to
    the filter of the same name.
  - Add `#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
    #[serde(default, deny_unknown_fields)] pub struct Logging { pub
    level: Level }`, and a `pub logging: Logging` field on `Config`.

  In `crates/oxide-config/src/default.toml`, append the `[logging]`
  table exactly as in contracts/config-and-cli.md, with its comment line
  and `level = "info"`, after a blank line.

  Tests, extending the module:
  - `parse("[logging]\nlevel = \"debug\"")` gives `Level::Debug`;
  - `parse("[server]\nport = 25570")` (no `[logging]`) gives
    `Level::Info`;
  - add these to `invalid_files_are_rejected`:
    `[logging]\nlevel = "loud"`, `[logging]\nlevel = "INFO"`,
    `[logging]\nlevel = "off"` and `[logging]\nlvl = "info"`.

  The existing `default_file_matches_defaults` test must still pass.
  Run `cargo test -p oxide-config`.
- [X] T009 [US2] In `crates/oxide/src/main.rs` (`run`), right after
  `oxide_config::load` and before applying the flags, call
  `log::set_max_level(config.logging.level.into())` (research.md §2,
  FR-004)
- [X] T010 [US2] In `crates/oxide/tests/output.rs` add
  `invalid_level_is_logged_on_stdout`: write `[logging]\nlevel =
  "loud"` to `<dir>/config.toml`. Assert that the exit code is 1, stderr
  is empty, and the first stdout line passes `is_log_line(…, "ERROR")`.
  Assert that stdout contains `info`, because the serde error lists the
  allowed variants. Run `cargo test`.

**Checkpoint**: US1 and US2 both work

---

## Phase 5: User Story 3 - Level flag (Priority: P3)

**Goal**: `--log-level <LEVEL>` takes priority over `logging.level` for
one run and is never written to the file

**Independent Test**: with `level = "info"` in the file,
`oxide --log-level debug` logs a `DEBUG` line per ping and leaves the
file unchanged; `--log-level loud` exits with code 2

### Implementation for User Story 3

- [X] T011 [US3] In `crates/oxide/src/main.rs`:
  - Add a `Cli` field
    `/// Minimum level of messages to print (overrides logging.level).`
    `#[arg(long, value_enum)] log_level: Option<oxide_config::Level>`.
  - Give `init_logging` a parameter `level: log::LevelFilter`, and call
    it with `cli.log_level.unwrap_or_default().into()` (the start
    level).
  - In `run`, replace the T009 call with
    `log::set_max_level(cli.log_level.unwrap_or(config.logging.level)
    .into())` (the final level, research.md §2, FR-006).

  Add `Cli` tests:
  - `["--log-level", "debug"]` gives `Some(Level::Debug)`;
  - no flag gives `None`;
  - add `["--log-level", "loud"]` and `["--log-level", "INFO"]` to
    `invalid_flags_are_rejected`.
- [X] T012 [US3] In `crates/oxide/tests/output.rs` add
  `log_level_flag_hides_info`: in a new empty tempdir, run the binary
  with `[dir, "--log-level", "warn", "--address", "203.0.113.1"]`
  (TEST-NET-3, not a local address, so the bind fails at once). Assert
  that:
  - the exit code is 1;
  - stdout has no line containing `created` (the INFO line is hidden by
    the flag);
  - exactly one line passes `is_log_line(…, "ERROR")` and contains
    `failed to bind`;
  - `<dir>/config.toml` exists and still contains `level = "info"` (the
    flag was not written).

  Run `cargo test`.

**Checkpoint**: all three stories work

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: docs and final validation

- [X] T013 [P] In `README.md`, update the "Configuration" section:
  - add `[--log-level <LEVEL>]` to the usage line;
  - add the `[logging]` table to the default file block, copied from
    `crates/oxide-config/src/default.toml`;
  - add a short "Logging" paragraph: all output goes to stdout as
    `<UTC timestamp> <LEVEL> <message>`; `logging.level` and
    `--log-level` pick `error`, `warn`, `info` (default), `debug` or
    `trace`; `debug` shows one line per connection.

  Stay within 80 columns.
- [X] T014 Run `cargo fmt --all`, `cargo clippy --all-targets --
  -D warnings` and `cargo test` at the repository root, and fix anything
  they report
- [X] T015 Run scenarios 1–9 of
  `specs/003-stdout-logging/quickstart.md` against the release build in a
  scratch directory, using a `python3 -I` driver for processes and
  pings. Record the results in a note at the end of this file

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: T001 first, then T002 and T003 in parallel
- **US1 (Phase 3)**: needs Setup. T004, T006 and T007 can run in
  parallel with each other (different files). T005 (`main.rs`) can run
  alongside them, and all four finish before the checkpoint test run.
- **US2 (Phase 4)**: needs US1 (logger exists); T008 → T009 → T010
- **US3 (Phase 5)**: needs US2 (`Level` type and the T009 call); T011 →
  T012
- **Polish (Phase 6)**: needs all stories

### Within Each User Story

- `oxide-config` changes come before `main.rs` wiring
- Tests are written in the same task as the code, or right after it, and
  run before moving on

### Parallel Opportunities

- T002 ∥ T003
- T004 ∥ T005 ∥ T006 ∥ T007 (four different files)
- T013 ∥ T014

---

## Parallel Example: User Story 1

```bash
Task: "T004 output.rs process tests (fatal + config error on stdout)"
Task: "T005 init_logging + error!/info! in crates/oxide/src/main.rs"
Task: "T006 created → log::info! in crates/oxide-config/src/lib.rs"
Task: "T007 warn!/debug! + outcome in crates/oxide/src/lib.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1: Setup (T001–T003)
2. Phase 3: US1 (T004–T007)
3. **Stop and validate**: `cargo test`; output is consistent at `info`

### Incremental Delivery

1. Add US1: all output becomes log lines on stdout (MVP)
2. Add US2: `logging.level` in `config.toml`
3. Add US3: `--log-level`
4. Polish: README, lint, quickstart

---

## Notes

- 15 tasks; the target is about 40 lines of non-test Rust
- Commit with Conventional Commits, e.g.
  `feat: log to stdout with a configurable level`
- Features 001 and 002 are still uncommitted
- T015 results (2026-12-05, release build, `python3 -I` driver):
  1. A default start printed `INFO created ./config.toml` and
     `INFO listening on 127.0.0.1:25565` with timestamps like
     `2026-12-05T03:01:08.166Z`. stderr was empty, the new file has
     `[logging]`, and a ping logged nothing.
  2. A bad config, a file as the folder, and a busy port each gave one
     `ERROR` line on stdout, empty stderr, and exit code 1.
  3. A `[server]`-only file started at `info`, and the file was
     unchanged.
  4. At `debug`: `ping answered`, `join refused`, and
     `dropped: timed out` after 5 s.
  5. At `warn`, a normal start and a ping printed nothing.
  6. `level = "loud"` gave an `ERROR` with line and column and
     "expected one of `error`, `warn`, `info`, `debug`, `trace`", exit
     code 1.
  7. `--log-level debug` showed debug lines and left the file unchanged;
     `--log-level warn` in a new folder hid `INFO created`.
  8. `--log-level loud` exited with code 2; `--help` lists the possible
     values.
  9. 100 simultaneous pings at `debug` gave 100 whole
     `ping answered` lines.
- The `[logging]` comment in `default.toml` follows the style the user
  had given the rest of the template (lower case, no final period), and
  `contracts/config-and-cli.md` was synced to the real file.
- Follow-up (2026-12-05): migrated from `log` and `env_logger` to
  `tracing` and `tracing-subscriber` (`fmt` only), at the user's request.
  - The reload layer replaced `log::set_max_level`.
  - Each connection runs in `info_span!("conn", %peer)`, and its events no
    longer format the peer by hand.
  - Timestamps now have microseconds and levels are right-aligned to 5
    characters, both accepted by the user. The `is_log_line` helper in
    `crates/oxide/tests/output.rs` was updated to match.
  - Checked again by hand: 100 simultaneous pings gave 100 whole lines; a
    closed stdout pipe did not stop the server; `warn` printed nothing.

  The tasks above keep their original wording. research.md §1–§2, plan.md,
  data-model.md, spec.md (FR-002, Session 2026-12-05) and
  contracts/log-output.md describe the current design.
- Follow-up (2026-12-05): colour on terminals, at the user's request.
  - `tracing-subscriber` gained the `ansi` feature, and `init_logging`
    uses `.with_ansi(stdout.is_terminal() && NO_COLOR unset or empty)`.
  - Checked by hand: on a pty (via `script`) the timestamp is dimmed and
    `INFO` is green; with `NO_COLOR=1` on a pty, and through a pipe, the
    output has no escape codes.
  - `cargo test` (which reads stdout through pipes) still passes.

  spec.md (Assumptions, Session 2026-12-05), research.md §1, plan.md,
  data-model.md, contracts/log-output.md and quickstart.md (scenario 10)
  were updated.
