# Feature Specification: Stdout Logging

**Feature Branch**: `003-stdout-logging`

**Created**: 2026-12-04

**Status**: Draft

**Input**: User description: "Add logging support. For now there will only
be logging to stdout. There must be a logging.level option in
config.toml."

## Clarifications

### Session 2026-12-04

- Q: Should `logging.level` also have a command-line flag, like
  `--address` and `--port`? → A: Yes, `--log-level`. It overrides the file
  for one run, following the same priority: flag, then file, then
  default.
- Q: Where do fatal startup errors (bad config, port in use) go? → A: They
  become log lines on stdout like every other message, are always shown
  whatever the level, and the exit code stays 1.

### Session 2026-12-05

- Q: Must timestamps have millisecond precision, with unpadded levels?
  → A: No. Microsecond precision is accepted, and the level may be
  right-aligned to 5 characters (`" INFO"`, `"DEBUG"`). This came with
  the move to a library that supports per-connection context.
- Q: Should the output be coloured? → A: Yes, but only when stdout is a
  terminal and `NO_COLOR` is not set. Files, pipes and service logs get
  plain text.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Readable, consistent server output (Priority: P1)

An operator runs oxide in a terminal or under a service manager. Every
message the server prints, from startup to shutdown, is one line on stdout
with a timestamp, a severity level and the message. The operator can tell
when something happened and how serious it was, and can collect
everything from a single stream.

**Why this priority**: consistent, timestamped output is the base for
everything else. Levels only matter once messages have a common shape
and destination.

**Independent Test**: start oxide with the default config and check that
the "created config" (on first start) and "listening" lines are on stdout,
each starting with a timestamp and `INFO`. Nothing goes to stderr. Start
it with a broken `config.toml`: one `ERROR` line on stdout, exit code 1.

**Acceptance Scenarios**:

1. **Given** default settings, **When** oxide starts, **Then** stdout
   shows `… INFO listening on 127.0.0.1:25565`, where `…` is the timestamp.
2. **Given** an invalid `config.toml` or a port already in use, **When**
   oxide starts, **Then** stdout shows one `ERROR` line describing the
   problem (with the same details as today: file path, line and column,
   or the address), nothing goes to stderr, and the exit code is 1.
3. **Given** a running server, **When** accepting a connection fails,
   **Then** a `WARN` line is printed and the server keeps running.

---

### User Story 2 - Choose verbosity in config.toml (Priority: P2)

An operator wants a quiet server in normal use and detailed output when
troubleshooting. They set `logging.level` in `config.toml` to one of
`error`, `warn`, `info`, `debug` or `trace`. Messages below that level are
not printed.

**Why this priority**: this is the option the user asked for. It needs
US1's leveled output to have any effect.

**Independent Test**: set `level = "debug"` under `[logging]`, restart,
and ping the server: a `DEBUG` line per connection appears. Set
`level = "warn"` and restart: the `INFO listening` line is gone, and only
warnings and errors are printed.

**Acceptance Scenarios**:

1. **Given** a folder without `config.toml`, **When** oxide starts,
   **Then** the created file contains a commented `[logging]` table with
   `level = "info"`.
2. **Given** an existing `config.toml` without a `[logging]` table (for
   example one created by the previous version), **When** oxide starts,
   **Then** the level is `info` and the file is not modified.
3. **Given** `level = "debug"`, **When** a client pings the server or tries
   to join, **Then** a `DEBUG` line names the client address and what
   happened (ping answered, join refused, or connection dropped and why).
4. **Given** `level = "warn"`, **When** oxide starts normally, **Then** no
   `INFO` or `DEBUG` lines are printed.
5. **Given** `level = "loud"` (not a valid level), **When** oxide starts,
   **Then** it exits 1 with an `ERROR` line naming the file, the position
   and the allowed values.

---

### User Story 3 - Override the level for one run (Priority: P3)

An operator wants to debug a problem once without editing the file. They
start `oxide --log-level debug`. The flag takes priority over
`logging.level` for that run, and the file is unchanged.

**Why this priority**: convenient, but the file option already covers
changing the level.

**Independent Test**: with `level = "info"` in the file, start
`oxide --log-level debug` and ping: `DEBUG` lines appear, and
`config.toml` is byte-for-byte unchanged.

**Acceptance Scenarios**:

1. **Given** `level = "info"` in the file, **When** oxide starts with
   `--log-level debug`, **Then** `DEBUG` lines are printed and the file is
   unchanged.
2. **Given** `--log-level loud`, **When** oxide starts, **Then** it exits
   with a usage error (exit code 2) listing the allowed values.
3. **Given** `--help`, **When** oxide runs, **Then** `--log-level` and its
   allowed values are listed.

---

### Edge Cases

- A config error happens before the level is known: the `ERROR` line is
  still printed, since errors are shown at every level.
- Many clients connecting at once at `debug` level: each line stays
  whole and is never mixed with another line.
- stdout is closed or redirected to a full disk: the server keeps
  serving clients; losing log lines must not crash it.
- `--help` and command-line usage errors keep their current output and
  exit codes (0 and 2); they are not log lines.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every message the server prints while starting or running
  MUST be one log line on stdout. Nothing MUST be written to stderr,
  except command-line usage errors (FR-010).
- **FR-002**: Each log line MUST contain, in this order: a timestamp
  (UTC, ISO 8601, microsecond precision), the level in upper case and
  right-aligned to 5 characters (`ERROR`, ` WARN`, ` INFO`, `DEBUG`,
  `TRACE`) and the message.
- **FR-003**: `config.toml` MUST support `logging.level` in a `[logging]`
  table, with the values `error`, `warn`, `info`, `debug` and `trace`
  (lower case). The default is `info`. Any other value MUST stop startup
  with the existing config error behaviour (file, position, problem).
- **FR-004**: Messages below the effective level MUST NOT be printed.
  `ERROR` lines MUST always be printed, including errors that happen
  before the configuration is read.
- **FR-005**: The default `config.toml` written on first start MUST
  include the `[logging]` table with `level = "info"` and a comment
  listing the allowed values. Existing files are never rewritten.
- **FR-006**: The server MUST accept `--log-level <level>` with the same
  allowed values. It overrides `logging.level` for that run only and is
  never written to the file. Priority: flag, then file, then default.
- **FR-007**: The server MUST log at these levels:
  - `ERROR`: fatal startup errors (folder, config file, bind), followed
    by exit code 1
  - `WARN`: failing to accept a connection
  - `INFO`: config file created; listening on `<address>:<port>`
  - `DEBUG`: per connection, the client address and the outcome: ping
    answered, join refused, or connection dropped with the reason (for
    example timed out, closed early)
- **FR-008**: Concurrent connections MUST NOT produce interleaved or
  partial lines.
- **FR-009**: Failing to write a log line MUST NOT stop the server or
  affect clients.
- **FR-010**: `--help`, `--version` and command-line usage errors keep
  their current behaviour and exit codes.
- **FR-011**: Client-facing behaviour (ping reply, join refusal) MUST NOT
  change.

### Key Entities

- **Log level**: an ordered severity: `error` < `warn` < `info` < `debug`
  < `trace` (each one includes all the levels before it).
- **Log line**: timestamp, level and message, written as one line to
  stdout.
- **Logging settings**: `logging.level` in `config.toml`, which
  `--log-level` overrides.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of server messages, fatal errors included, appear on
  stdout as timestamped, leveled lines. A service manager capturing only
  stdout sees everything.
- **SC-002**: At the default level, a normal start prints at most 2
  lines (config created, listening), and pings print nothing.
- **SC-003**: At `debug`, every client connection produces exactly one
  line describing its outcome.
- **SC-004**: An operator can switch to detailed output and back in
  under 1 minute (one line in the file or one flag, then a restart).
- **SC-005**: 100 simultaneous pings at `debug` produce 100 whole,
  non-interleaved lines.

## Assumptions

- "Only stdout" means there is no log file, rotation or remote logging in
  this feature; those may come later.
- Timestamps are in UTC so that lines sort and compare the same on any
  machine.
- There is no `off` level. Errors are always printed, because a silent
  failed start would be confusing.
- Colours are shown only on a terminal. When stdout is a file, a pipe or
  a service log, or when `NO_COLOR` is set to a non-empty value
  (https://no-color.org), output is plain text with no escape codes, so
  it reads the same everywhere it is stored. This changed on
  2026-12-05; the first version never used colour.
- The level is read once at startup; changing it needs a restart.
- No environment variable controls the level; the file and the flag are
  enough.
- The simplicity constraint from the earlier features still holds.
