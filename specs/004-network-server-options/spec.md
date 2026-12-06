# Feature Specification: Network and Server Options

**Feature Branch**: `004-network-server-options`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "Rename server.{address,port} to
network.{address,port}, and add support for server.motd and
server.max_players."

## Clarifications

### Session 2026-12-05

- Q: How are existing files with `address`/`port` under `[server]`
  handled? → A: Like any other unknown key: startup stops with the
  existing unknown-key error. There is no special hint and no migration.
- Q: Do the new options get command-line flags? → A: Yes, `--motd` and
  `--max-players`, with the same priority as the other flags: flag, then
  file, then default.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Network settings under `[network]` (Priority: P1)

An operator configures where the server listens in a `[network]` table,
which separates connection settings from the server's identity
(`[server]`). The options keep their meaning and defaults; only the table
changes.

**Why this priority**: the rename changes the file format every other
story builds on, and it breaks existing files, so it comes first.

**Independent Test**: start oxide in an empty folder. The created
`config.toml` has `[network]` with `address = "127.0.0.1"` and
`port = 25565`, and the server listens there. Set `network.port = 25570`
and restart: it listens on 25570. A file with `address` or `port` under
`[server]` stops startup with the unknown-key error.

**Acceptance Scenarios**:

1. **Given** a folder without `config.toml`, **When** oxide starts,
   **Then** the created file has a `[network]` table with `address` and
   `port`, and has no `address` or `port` under `[server]`.
2. **Given** `[network]` with `port = 25570`, **When** oxide starts,
   **Then** it listens on port 25570.
3. **Given** a file from the previous version (`[server]` with `address`
   and/or `port`), **When** oxide starts, **Then** it exits with code 1
   and an error naming the unknown key and its position, like any other
   unknown key.
4. **Given** `--address` and `--port`, **When** oxide starts, **Then**
   they override `network.address` and `network.port` exactly as they
   overrode the old keys.

---

### User Story 2 - Custom message of the day (Priority: P2)

An operator names their server. They set `server.motd` in `config.toml`,
and players see that text in the multiplayer server list instead of the
built-in `an oxide server`.

**Why this priority**: the MOTD is the first thing players see. It is the
most visible way to tell servers apart, and the main reason for the new
options.

**Independent Test**: set `motd = "Kyomi's test server"` under
`[server]`, restart, and refresh a 1.0 client's server list: the entry
shows that text. A raw ping returns `Kyomi's test server§0§20`.

**Acceptance Scenarios**:

1. **Given** a folder without `config.toml`, **When** oxide starts,
   **Then** the created file has `motd = "an oxide server"` under
   `[server]`, and the server list shows `an oxide server` as before.
2. **Given** `server.motd = "Survival — season 2"`, **When** a client
   pings, **Then** the server list shows `Survival — season 2`.
3. **Given** `--motd "Testing"`, **When** a client pings, **Then** the
   list shows `Testing`, and `config.toml` is unchanged.
4. **Given** a MOTD that contains `§`, is longer than 64 characters, or
   contains a line break or another control character, **When** oxide
   starts (from the file or the flag), **Then** it exits with an error
   that names the option and the rule broken.

---

### User Story 3 - Custom player limit (Priority: P3)

An operator sets `server.max_players`, and the server list shows it as
the maximum, e.g. `0/50`.

**Why this priority**: it is shown in the list, but since nobody can join
yet it only changes the displayed number.

**Independent Test**: set `max_players = 50`, restart and ping. The list
shows `0/50`, and a raw ping returns `an oxide server§0§50`.

**Acceptance Scenarios**:

1. **Given** a folder without `config.toml`, **When** oxide starts,
   **Then** the created file has `max_players = 20` under `[server]`.
2. **Given** `server.max_players = 50`, **When** a client pings, **Then**
   the list shows `0/50`.
3. **Given** `--max-players 100`, **When** a client pings, **Then** the
   list shows `0/100`, and the file is unchanged.
4. **Given** `max_players = 0`, a negative number, a value above
   2,147,483,647, or a non-integer, **When** oxide starts, **Then** it
   exits with an error naming the option (exit code 1 for the file, a
   usage error with exit code 2 for the flag).

---

### Edge Cases

- `[server]` is present but empty, or missing: `motd` and `max_players`
  use their defaults.
- `[network]` is missing: address and port use their defaults.
- The MOTD is empty (`motd = ""`): this is allowed, and the list shows a
  blank description.
- The MOTD has non-ASCII text (accents, CJK, emoji): it is allowed and
  shown as the client renders it. The 64-character limit counts
  characters as the client does: UTF-16 code units, so an emoji counts as
  2.
- The MOTD has leading or trailing spaces: they are kept as written.
- At `debug`, ping lines stay as in feature 003, and the MOTD is not
  logged on every ping.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The listen address and port MUST be read from
  `network.address` and `network.port` in a `[network]` table, with the
  same types, validation and defaults as before (`"127.0.0.1"` and `25565`).
- **FR-002**: `server.address` and `server.port` MUST no longer be
  accepted. Like any other unknown key, they stop startup with the
  existing unknown-key error (file, position, key name).
- **FR-003**: `config.toml` MUST support `server.motd`, a text value shown
  as the server's description in the server list. The default is
  `"an oxide server"`.
- **FR-004**: The MOTD MUST be at most 64 characters (counted as UTF-16
  code units) and MUST NOT contain `§` or any control character
  (including line breaks and tabs). An empty MOTD is allowed.
- **FR-005**: `config.toml` MUST support `server.max_players`, an integer
  from 1 to 2,147,483,647, shown as the maximum in the server list. The
  default is `20`.
- **FR-006**: The server MUST accept `--motd <text>` and
  `--max-players <n>`, with the same validation, overriding the file
  options for one run only. `--address` and `--port` now override
  `network.address` and `network.port`. Priority stays: flag, then file,
  then default. Flags are never written to the file.
- **FR-007**: The server-list reply MUST use the effective MOTD and
  maximum player count. The current player count stays 0.
- **FR-008**: The default `config.toml` written on first start MUST
  contain:
  - a `[server]` table with `motd` and `max_players`;
  - a `[network]` table with `address` and `port`;
  - the existing `[logging]` table.

  Each option has a short comment in the style of the current template.
- **FR-009**: An invalid MOTD or player limit in the file MUST stop
  startup with the existing config error behaviour: an `ERROR` line naming
  the file and position, and exit code 1. An invalid flag value is a
  usage error with exit code 2.
- **FR-010**: Join attempts are still refused with the same message, and
  the startup and connection log lines are unchanged.

### Key Entities

- **Network settings** (`[network]`): `address` and `port`, where the
  server listens.
- **Server settings** (`[server]`): `motd` and `max_players`, how the
  server presents itself in the server list.
- **Effective settings**: each option resolved by priority, flag then
  file then default, once at startup.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An operator can rename their server, as seen in a 1.0
  client's server list, by editing one line and restarting, in under 1
  minute.
- **SC-002**: The server list shows the configured MOTD and maximum on
  100% of refreshes.
- **SC-003**: Every invalid MOTD or player limit (file or flag) stops
  startup with a message that names the option. The client never
  receives a reply it cannot display.
- **SC-004**: A file from the previous version fails with a message that
  names the offending key and line, so the operator can find what to
  change in under 1 minute.
- **SC-005**: Starting with any combination of flags leaves
  `config.toml` byte-for-byte unchanged.

## Assumptions

- The 64-character MOTD limit keeps the whole server-list reply
  (`<motd>§<online>§<max>`) within the 1.0 client's limit of 100
  characters for that text. The plan must check this limit; a longer
  reply makes the client show "Can't connect to server" instead of the
  entry.
- `§` is rejected because the 1.0 server list uses it as the field
  separator. Colour codes are not supported in the 1.0 server list
  anyway.
- `max_players` only affects what the list shows; nobody can join yet.
  The current player count stays 0.
- The 2,147,483,647 upper bound matches the largest player count the
  vanilla protocol can represent.
- Flag names follow the option names (`--motd`, `--max-players`). The
  existing `--address` and `--port` keep their names even though the keys
  moved to `[network]`.
- Nothing has been released, so breaking old config files is acceptable.
- The simplicity constraint from the earlier features still holds.
