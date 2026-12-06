# Feature Specification: Server Configuration

**Feature Branch**: `002-server-configuration`

**Created**: 2026-12-04

**Status**: Draft

**Input**: User description: "Add configuration support. It must support
configuring the server via command flags and a configuration file
(config.toml). If config.toml does not exist, it must be created
automatically. The TOML options will be: server.address, server.port, and
the CLI must have a positional argument indicating which folder it should
start the server in, where the default is the current folder (.). The
flags take priority over the file."

## Clarifications

### Session 2026-12-04

- Q: What happens if the server folder given on the command line does not
  exist? → A: It is created (with any missing parents), and the default
  `config.toml` is written inside it.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - First start creates an editable config (Priority: P1)

An operator starts oxide in a folder with no `config.toml`. The server
writes a `config.toml` with the default settings and comments explaining
each option, then starts with those settings. The operator can open the
file, change the address or port, and restart to apply the change.

**Why this priority**: a settings file that is persistent and
self-documenting is the base of configuration. Without it no setting
survives a restart.

**Independent Test**: start oxide in an empty folder; check that
`config.toml` appears with `server.address = "127.0.0.1"` and
`server.port = 25565`, and that the server listens on `127.0.0.1:25565`.
Change the port in the file, restart, and check that the server listens
on the new port.

**Acceptance Scenarios**:

1. **Given** a folder without `config.toml`, **When** oxide starts there,
   **Then** `config.toml` is created with the default values and the
   server listens on `127.0.0.1:25565`.
2. **Given** a `config.toml` with `server.port = 25570`, **When** oxide
   starts, **Then** it listens on port 25570 and the file is not
   modified.
3. **Given** a `config.toml` that sets only `server.port`, **When** oxide
   starts, **Then** the address falls back to its default `127.0.0.1`.
4. **Given** a `config.toml` with a syntax error, an invalid value (for
   example `server.port = 70000` or `server.address = "abc"`) or an
   unknown key, **When** oxide starts, **Then** it exits with an error
   that names the problem and its location in the file, and does not
   start listening.

---

### User Story 2 - Choose the server folder (Priority: P2)

An operator runs several servers from one machine, each in its own folder.
They start oxide with the folder as a positional argument, for example
`oxide servers/creative`. The server uses that folder: it reads (or
creates) the `config.toml` there. Without the argument it uses the current
folder.

**Why this priority**: it lets one installation run many servers and work
from any working directory, but the default (current folder) already
covers the single-server case.

**Independent Test**: from any directory, run oxide with the path of a
non-existent folder and check that the folder and its `config.toml` are
created. Run it again and check that the existing file is reused.

**Acceptance Scenarios**:

1. **Given** no positional argument, **When** oxide starts, **Then** it
   uses `config.toml` in the current folder.
2. **Given** the argument `servers/creative` and that folder exists,
   **When** oxide starts, **Then** it uses `servers/creative/config.toml`.
3. **Given** the argument names a folder that does not exist, **When**
   oxide starts, **Then** the folder (with any missing parents) and a
   default `config.toml` inside it are created, and the server starts.
4. **Given** the argument names an existing file rather than a folder,
   **When** oxide starts, **Then** it exits with an error naming the path.

---

### User Story 3 - Override settings with flags (Priority: P3)

An operator wants to run the server once on a different port, or script
it, without editing the file. They pass `--port` and/or `--address` on the
command line. Flags take priority over the file for that run, and the file
is left unchanged.

**Why this priority**: useful for quick tests and scripts, but the file
already covers persistent configuration.

**Independent Test**: with `config.toml` setting port 25565, start
`oxide --port 25570`; check that the server listens on 25570 and the file
still says 25565.

**Acceptance Scenarios**:

1. **Given** `config.toml` sets port 25565, **When** oxide starts with
   `--port 25570`, **Then** it listens on 25570 and `config.toml` is
   unchanged.
2. **Given** `--address 127.0.0.1` and no `--port`, **When** oxide starts,
   **Then** it listens on `127.0.0.1` with the port from the file.
3. **Given** a folder without `config.toml` and `--port 25570`, **When**
   oxide starts, **Then** `config.toml` is created with the default values
   (port 25565), not the flag values, and the server listens on 25570.
4. **Given** an invalid flag value (`--port abc`) or an unknown flag,
   **When** oxide starts, **Then** it exits with an error and a short
   usage message.
5. **Given** `--help`, **When** oxide runs, **Then** it prints the
   positional argument, the flags and their defaults, and exits without
   starting the server.

---

### Edge Cases

- `config.toml` exists but cannot be read, or cannot be created because
  the folder is not writable: exit with an error naming the file and the
  reason.
- `config.toml` exists but is empty: every setting uses its default.
- Valid file but the resulting address/port cannot be bound (in use,
  not local): exit with the existing "failed to bind <address>" error,
  which shows the final address after flags.
- The positional argument is given together with flags, in any order:
  both apply.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST take an optional positional argument naming
  the server folder; the default is the current folder (`.`).
- **FR-002**: If the server folder does not exist, the server MUST create
  it, including missing parent folders. If the path exists but is not a
  folder, the server MUST exit with an error naming it.
- **FR-003**: The server MUST read its settings from `config.toml` inside
  the server folder.
- **FR-004**: If `config.toml` does not exist, the server MUST create it
  with every option set to its default value, with a comment above each
  option describing it, and print a line saying the file was created.
- **FR-005**: `config.toml` MUST support exactly these options, in a
  `[server]` table:
  - `server.address`: IP address to listen on (IPv4 or IPv6), default
    `"127.0.0.1"`
  - `server.port`: TCP port to listen on, 1–65535, default `25565`
- **FR-006**: Options missing from `config.toml` MUST fall back to their
  defaults; the server MUST NOT rewrite an existing file.
- **FR-007**: A syntax error, an invalid value or an unknown key in
  `config.toml` MUST stop the server before it listens, with an error that
  names the file, the problem and its location.
- **FR-008**: The server MUST accept the flags `--address <ip>` and
  `--port <port>`, which override the matching file option for that run
  only. Flags MUST NOT be written to `config.toml`.
- **FR-009**: Invalid flag values and unknown flags MUST stop the server
  with an error and a usage message; `--help` MUST print usage (positional
  argument, flags, defaults) and exit successfully without starting the
  server.
- **FR-010**: The startup line MUST show the address and port actually
  used, after flags are applied.
- **FR-011**: Behaviour for clients (server-list ping, join refusal) MUST
  stay as in feature 001; only the listen address and port become
  configurable. Message of the day and player counts stay fixed.

### Key Entities

- **Server folder**: the directory one server instance runs from; holds
  `config.toml` (and, in later features, other server data).
- **Configuration file** (`config.toml`): persistent settings, edited by
  the operator; `server.address` and `server.port`.
- **Command-line options**: optional server folder plus `--address` and
  `--port` overrides, applied for one run.
- **Effective settings**: the result of merging, with this priority:
  flag, then file value, then default.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An operator can start a new server on a custom port in under
  1 minute (start once, edit one line, restart), without reading any
  docs other than the generated file.
- **SC-002**: In 100% of cases, the address and port the server listens
  on follow the priority flag > file > default.
- **SC-003**: Every invalid configuration (file or flags) stops startup
  with a message that names the offending option, with no partially
  started server.
- **SC-004**: Starting with flags never changes `config.toml` (byte for
  byte identical before and after).
- **SC-005**: Two servers in different folders can run side by side on
  different ports from the same installation.

## Assumptions

- Flag names mirror the option names: `--address` and `--port`. There are
  no short forms.
- Unknown keys in `config.toml` are rejected (not ignored), so typos are
  caught; this matches the behaviour of the earlier oxide implementation.
- The created `config.toml` contains defaults, never flag values, so the
  file reflects the persistent setup.
- Only `config.toml` lives in the server folder for now; later features
  (world, logs) will use the same folder.
- Settings are read once at startup; changes need a restart (no hot
  reload).
- The simplicity constraint from feature 001 still holds: the least code
  and fewest abstractions that meet these requirements.
