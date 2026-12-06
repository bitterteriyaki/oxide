# Feature Specification: Login Keep-Alive

**Feature Branch**: `006-login-keep-alive`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "Accept the login and keep the connection
alive (Minecraft 1.0, protocol 22). Today a client that passes the join
checks of feature 005 is kicked with "Joining is not supported yet".
Instead, the server answers the client's login request with the 0x01
Login Request packet (entity id, map seed, server mode, dimension,
difficulty, world height, max players — fixed values, no new config),
then keeps the connection alive: it sends a 0x00 Keep Alive every few
seconds and accepts the client's keep-alive replies. The visible result:
a real 1.0 client stays on the "Downloading terrain..." screen without
being disconnected, the log shows that the player joined, and when the
client quits (0xFF disconnect or socket close) the log shows that it
left. Out of scope: spawn position, player position and look, chunks,
the world, other players, and counting joined players in the
server-list ping."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A 1.0 client gets in and stays connected (Priority: P1)

A player with a Minecraft 1.0 client clicks "Join Server". Until now a
client that passed the join checks of feature 005 was disconnected with
"Joining is not supported yet". Now the server accepts the login: the
client leaves the "Logging in..." screen and shows "Downloading
terrain...". There is no world yet, so the client stays on that screen,
but the server keeps the connection alive and the player is not
disconnected. The operator sees in the log that the player joined.

**Why this priority**: it is the first time a player stays connected.
Every later step (spawning, chunks, movement) builds on a connection
that lives past the login.

**Independent Test**: join with a real 1.0 client. It shows
"Downloading terrain..." and is still connected 5 minutes later. The
server log has one `INFO` line saying that the player joined. A scripted
client that logs in gets the login answer and then keep-alive messages
at a steady pace.

**Acceptance Scenarios**:

1. **Given** a running server, **When** a client completes the handshake
   and sends a login request that passes every check of feature 005,
   **Then** the server answers with the login acceptance instead of the
   "Joining is not supported yet" disconnect.
2. **Given** an accepted login, **When** time passes, **Then** the server
   sends the client a keep-alive message at least once every 5 seconds.
3. **Given** an accepted login, **When** the client answers keep-alives
   (or sends its own), **Then** the server reads them and the connection
   stays open.
4. **Given** scenario 1, **When** the operator reads the log, **Then**
   there is one `INFO` line naming the player and saying that it joined.
5. **Given** a running server, **When** a client fails any check of
   feature 005, **Then** it gets the same disconnect message as before.

---

### User Story 2 - The operator sees when a player leaves (Priority: P2)

The player closes the game, goes back to the title screen, or loses the
connection. The server notices, stops sending keep-alives to that
client, and the operator sees in the log that the player left and why.

**Why this priority**: without it, departed players would linger as
open connections and the log would show joins without leaves. The main
flow (staying connected) works without it.

**Independent Test**: join with a real 1.0 client and then quit to the
title screen. The log has one `INFO` line saying that the player left.
With a scripted client, log in and then (a) send a disconnect message,
(b) close the socket, (c) stay silent. Each gives exactly one `INFO`
"left" line with a matching reason.

**Acceptance Scenarios**:

1. **Given** a joined player, **When** the client sends a disconnect
   message, **Then** the server closes the connection and logs one
   `INFO` line naming the player and saying that it quit.
2. **Given** a joined player, **When** the connection is closed or
   broken without a disconnect message, **Then** the server logs one
   `INFO` line naming the player and saying that the connection was
   lost.
3. **Given** a joined player, **When** the client sends nothing for 60
   seconds, **Then** the server closes the connection and logs one
   `INFO` line naming the player and saying that it timed out.

---

### Edge Cases

- **Unexpected message after joining**: a message the server does not
  handle in this state cannot be skipped, so the server closes the
  connection and logs that the player left because of an unexpected
  message. The messages a vanilla 1.0 client sends while it waits for
  the world MUST NOT trigger this.
- **Malformed data after joining**: a message that cannot be read
  closes the connection; the player is logged as having left.
- **Silence before joining**: the 5-second limit of feature 005 still
  applies to every step up to the login request. The 60-second limit
  applies only after the login is accepted.
- **Same name twice**: two clients with the same name can both be
  connected at once; nothing compares them yet.
- **More players than `max_players`**: nobody is turned away yet; the
  limit is only shown, as before.
- **Many players at once**: 100 joined clients stay connected at the
  same time, each receiving its keep-alives; one slow or broken client
  does not delay the others.
- **Server shutdown**: stopping the server closes every connection; no
  "left" lines are required for that.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A login request that passes every check of feature 005
  MUST be answered with the login acceptance message instead of the
  "Joining is not supported yet" disconnect.
- **FR-002**: The login acceptance MUST carry fixed values for the
  player's entity id, map seed, game mode, dimension, difficulty and
  world height, valid for a 1.0 client, and the configured
  `max_players` capped at 127 (the field holds one signed byte).
- **FR-003**: After accepting the login, the server MUST send the client
  a keep-alive message at least once every 5 seconds until the
  connection ends.
- **FR-004**: The server MUST read the keep-alive messages the client
  sends and keep the connection open.
- **FR-005**: The server MUST read and ignore every other message a
  vanilla 1.0 client sends while waiting for the world, so that a real
  client stays connected for at least 5 minutes.
- **FR-006**: A disconnect message from the client MUST end the
  connection. The server MUST log one `INFO` line naming the player and
  saying that it quit.
- **FR-007**: A closed or broken connection MUST end it and produce one
  `INFO` line naming the player and saying that the connection was lost.
- **FR-008**: A joined client that sends nothing for 60 seconds MUST be
  disconnected and produce one `INFO` line naming the player and saying
  that it timed out.
- **FR-009**: Any other message, or malformed data, after the login MUST
  close the connection and produce one `INFO` line naming the player
  and the reason.
- **FR-010**: An accepted login MUST produce one `INFO` line in the
  connection's context naming the player and saying that it joined.
  The `INFO` line of feature 005 for a passing login is replaced by it.
- **FR-011**: The checks, disconnect messages and log lines of feature
  005 for clients that fail a check MUST stay unchanged, as MUST the
  server-list ping (its online count stays 0).
- **FR-012**: The server MUST keep serving other connections while any
  number of players are joined.

### Key Entities

- **Login acceptance**: the server's answer to a valid login request. It
  tells the client its entity id and basic facts about the world (seed,
  game mode, dimension, difficulty, height) and the player limit.
- **Keep-alive**: a small message both sides send to show the connection
  is still alive. It carries an id that has no meaning yet.
- **Joined player**: a connection whose login was accepted. It has the
  player's name and lasts until the client quits, the connection is
  lost, or it times out.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A player joining with a vanilla 1.0 client reaches the
  "Downloading terrain..." screen within 1 second of clicking "Join
  Server", on a local network.
- **SC-002**: That client is still connected 5 minutes later, with no
  disconnect screen.
- **SC-003**: Every joined player produces exactly one "joined" line and,
  when it goes away, exactly one "left" line in the log.
- **SC-004**: 100 scripted clients joined at the same time all receive a
  keep-alive at least every 5 seconds for 30 seconds.
- **SC-005**: A joined client that goes silent is disconnected between 60
  and 65 seconds after its last message.

## Assumptions

- **No world yet**: the client stays on "Downloading terrain..." because
  the server sends no spawn position, position or chunks. Those are the
  next features.
- **Fixed world facts**: entity id, seed, game mode (survival),
  dimension (overworld), difficulty and world height (128, the 1.0
  height) are constants. No config options or flags are added.
- **`max_players`** is the existing configured value, capped at 127
  because the 1.0 client reads it as one signed byte. The client only
  uses it to lay out the player list; the server list keeps showing the
  full value.
- **One entity id for everyone** is acceptable: players cannot see each
  other yet.
- **60-second timeout** matches the vanilla 1.0 server's idle limit, so
  clients behave as they would on vanilla.
- **Keep-alive ids** are not checked: the 1.0 client sends its own
  keep-alives while it waits, and neither side measures latency yet.
- **Online count**: the server-list ping keeps reporting 0 players;
  counting joined players is a later feature.
- **Offline mode** and protocol version 22 stay as in feature 005.
