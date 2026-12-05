# Feature Specification: Server List Ping

**Feature Branch**: `001-server-list-ping`

**Created**: 2026-12-04

**Status**: Draft

**Input**: User description: "Add the initial version, which ONLY supports
the ping in the server list. Implement it using multiple crates as needed.
Do it in the simplest way possible; complicate the code as little as
possible."

## Clarifications

### Session 2026-12-04

- Q: Where do the listen address, port, MOTD and max-player count come
  from? → A: Fixed built-in values; no configuration file or arguments in
  this version.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See the server in the multiplayer list (Priority: P1)

A player running an unmodified Minecraft 1.0 client adds the oxide server
to their multiplayer server list. The list shows the server as online, with
its message of the day and its player count (current and maximum).

**Why this priority**: this is the whole feature. It is the first visible
sign that oxide is running and reachable, and the foundation that later
features (login, world) build on.

**Independent Test**: start the server, add `localhost` to a 1.0 client's
server list, and check that the entry shows the message of the day and
`0/20` instead of an error.

**Acceptance Scenarios**:

1. **Given** the server is running, **When** a 1.0 client refreshes its
   server list containing the server, **Then** the entry shows the message
   of the day and the player count `0/20`.
2. **Given** the server is running, **When** several clients refresh their
   lists at the same time, **Then** every one of them sees the server
   entry correctly.
3. **Given** the server answered a ping, **When** the same client refreshes
   again, **Then** it sees the same entry again.

---

### User Story 2 - Clear message when trying to join (Priority: P2)

A player selects the server and clicks "Join Server". Since this version
cannot let anyone play, the client is disconnected with a readable message
that says joining is not supported yet, instead of hanging or showing a
cryptic error.

**Why this priority**: joining is the obvious next action after seeing the
server in the list; a clear refusal avoids confusion, but the feature still
delivers value without it.

**Independent Test**: click "Join Server" on the oxide entry and check that
the client returns to a disconnect screen showing the message.

**Acceptance Scenarios**:

1. **Given** the server is running, **When** a 1.0 client tries to join,
   **Then** the client shows a disconnect screen with a message saying the
   server does not support joining yet.

---

### Edge Cases

- A connection that sends nothing, or closes immediately: the server drops
  it without affecting other connections and keeps running.
- A connection that sends unexpected or malformed data: the server closes
  that connection and keeps running.
- The port is already in use when the server starts: the server exits with
  a clear error message naming the address it tried.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The server MUST accept connections on all network interfaces,
  port 25565.
- **FR-002**: When a Minecraft 1.0 client sends a server-list ping, the
  server MUST reply with the message of the day, the current player count
  and the maximum player count, then close the connection.
- **FR-003**: The message of the day MUST be a fixed text (default:
  "An oxide server"), the current player count MUST be 0 and the maximum
  player count MUST be 20.
- **FR-004**: When a client tries to join, the server MUST disconnect it
  with a human-readable message stating that joining is not supported yet.
- **FR-005**: The server MUST handle many connections at the same time; a
  slow, idle or misbehaving connection MUST NOT delay replies to others.
- **FR-006**: Any other or malformed input MUST cause only that connection
  to be closed; the server MUST keep running.
- **FR-007**: The server MUST print a line when it starts listening,
  including the address and port.
- **FR-008**: This version MUST NOT implement anything beyond FR-001 to
  FR-007: no login, world, configuration file or command-line options.

### Key Entities

- **Server status**: what the server list shows; message of the day,
  current player count, maximum player count.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: An unmodified Minecraft 1.0 client shows the server as online
  with the correct message of the day and `0/20` on 100% of refreshes.
- **SC-002**: The server list entry appears in under 1 second after a
  refresh on a local network.
- **SC-003**: 100 simultaneous pings are all answered correctly.
- **SC-004**: A client that tries to join sees the explanatory message on
  its disconnect screen every time.
- **SC-005**: The server keeps running after idle, closed or malformed
  connections, with no restart needed.

## Assumptions

- Target client is unmodified vanilla Minecraft 1.0 (protocol 22), per the
  constitution's one-version-at-a-time rule.
- All values (address, port, message of the day, player counts) are fixed
  in this version; configuration is a later feature.
- The current player count is always 0, since nobody can join.
- The previous single-crate implementation was deleted on purpose; this
  version starts again from scratch.
- Planning constraint from the user: split the code into multiple crates
  where that helps, and keep everything as simple as possible, with the
  least code and fewest abstractions that meet the requirements.
