# Feature Specification: Join Handshake

**Feature Branch**: `005-join-handshake`

**Created**: 2026-12-05

**Status**: Draft

**Input**: User description: "Implement the initial handshake."

## Clarifications

### Session 2026-12-05

- Q: Where does the "initial handshake" stop? → A: The server answers
  the handshake in offline mode, then reads the login request and checks
  the client's protocol version and username. A client that passes both
  checks is still disconnected with "Joining is not supported yet";
  spawning in a world is a later feature.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A 1.0 client gets through the handshake (Priority: P1)

A player with a Minecraft 1.0 client clicks "Join Server". Until now the
server refused the connection on the client's first message. Now it
answers the handshake the way an offline-mode 1.0 server does. The client
moves on to log in, and the server reads that login request. The world
does not exist yet, so the player is then disconnected with the message
"Joining is not supported yet". The operator sees the attempt, with the
player's name, in the log.

**Why this priority**: the handshake is the first step of every join. It
also proves the server understands what the client sends before any
world exists.

**Independent Test**: join with a real 1.0 client. The disconnect screen
shows "Joining is not supported yet". The server log has an `INFO` line
with the player's name. A scripted client that sends a handshake gets the
offline-mode reply, and gets the same message after a valid login
request.

**Acceptance Scenarios**:

1. **Given** a running server, **When** a client sends a handshake with
   a valid username, **Then** the server replies with the offline-mode
   handshake answer (no account check).
2. **Given** a completed handshake, **When** the client sends a login
   request with protocol version 22 and the same username, **Then** the
   server disconnects it with "Joining is not supported yet".
3. **Given** scenario 2, **When** the operator reads the log, **Then**
   there is one `INFO` line naming the player and saying that the join
   was refused because joining is not supported yet.
4. **Given** a running server, **When** a client pings the server list,
   **Then** the reply is unchanged from feature 004.

---

### User Story 2 - Wrong-version clients are told why (Priority: P2)

A player whose client speaks another protocol version (older or newer
than 1.0) tries to join. Instead of a generic message, they get the same
message a vanilla 1.0 server gives: "Outdated client!" when their client
is older, and "Outdated server!" when it is newer.

**Why this priority**: it gives a clear reason for the most common
failure, but the main flow works without it.

**Independent Test**: with a scripted client, send a handshake and then
a login request with protocol version 21, and then with 23. The first
gets "Outdated client!" and the second "Outdated server!".

**Acceptance Scenarios**:

1. **Given** a completed handshake, **When** the login request carries a
   protocol version below 22, **Then** the server disconnects the client
   with "Outdated client!".
2. **Given** a completed handshake, **When** the login request carries a
   protocol version above 22, **Then** the server disconnects the client
   with "Outdated server!".
3. **Given** either case, **When** the operator reads the log, **Then**
   the `INFO` line names the player and the client's protocol version.

---

### User Story 3 - Invalid usernames are refused (Priority: P3)

A modified or broken client sends a username that a vanilla client
cannot have (empty, too long, or with characters outside the allowed
set). The server refuses it with "Invalid username" instead of passing
it on, so later features never see names that break chat or the log.

**Why this priority**: there is no account check in offline mode, so the
server is the only place that keeps names sane. It only matters for
non-vanilla clients.

**Independent Test**: with a scripted client, send handshakes with an
empty name, a 17-character name and a name with a space. Each gets
"Invalid username". Then send a valid handshake followed by a login
request with a different name: it also gets "Invalid username".

**Acceptance Scenarios**:

1. **Given** a running server, **When** the handshake carries an invalid
   username, **Then** the server disconnects the client with "Invalid
   username" without answering the handshake.
2. **Given** a completed handshake, **When** the login request carries a
   username different from the handshake's, **Then** the server
   disconnects the client with "Invalid username".

---

### Edge Cases

- **Silent client**: a client that stops sending at any step (before the
  handshake, between the handshake and the login request, or in the
  middle of a message) is dropped after the existing 5-second timeout,
  with no reply.
- **Malformed data**: a handshake or login request that cannot be read
  (truncated, or a text length that does not fit) drops the connection
  with no reply. The server keeps serving other clients.
- **Unexpected message after the handshake**: anything other than a login
  request drops the connection with no reply.
- **Other first bytes**: a first byte that is neither a ping nor a
  handshake is still answered with "Joining is not supported yet", as
  before.
- **Many clients at once**: 100 clients doing the handshake at the same
  time are all answered; one slow or broken client does not delay the
  others.
- **Same name twice**: nobody stays connected yet, so two clients with
  the same name are both handled independently.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: When a connection's first message is a handshake, the
  server MUST read the username it carries and, if the username is
  valid, reply with the offline-mode handshake answer.
- **FR-002**: A username MUST be 1 to 16 characters long and contain
  only ASCII letters, digits and underscores. Any other username MUST
  get the disconnect message "Invalid username".
- **FR-003**: After answering the handshake, the server MUST read the
  client's login request, which carries a protocol version and a
  username.
- **FR-004**: A login request with a protocol version below 22 MUST get
  "Outdated client!"; above 22, "Outdated server!".
- **FR-005**: A login request whose username differs from the
  handshake's MUST get "Invalid username".
- **FR-006**: A login request with protocol version 22 and the
  handshake's username MUST get "Joining is not supported yet".
- **FR-007**: The checks MUST run in this order: handshake username,
  protocol version, login username. Only the first failure is reported.
- **FR-008**: Every login request the server reads MUST produce one
  `INFO` log line in the connection's context. The line MUST name the
  username and the outcome, and for a version mismatch, the client's
  protocol version.
- **FR-009**: Silence for longer than 5 seconds at any step, malformed
  data, or an unexpected message after the handshake MUST close the
  connection without a reply, logged at `debug` as today.
- **FR-010**: The server-list ping and the handling of other first bytes
  MUST stay unchanged.
- **FR-011**: The server MUST NOT contact any external service to verify
  players (offline mode).

### Key Entities

- **Handshake**: the client's first message when joining. It carries
  the username. The server's reply says that no account check is done.
- **Login request**: the client's second message. It carries the
  client's protocol version and the username again.
- **Disconnect message**: the text shown to the player when the server
  closes the connection: "Joining is not supported yet", "Outdated
  client!", "Outdated server!" or "Invalid username".

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A player joining with a vanilla 1.0 client sees "Joining
  is not supported yet" on the disconnect screen within 1 second of
  clicking "Join Server", on a local network.
- **SC-002**: Clients sending protocol versions 21 and 23 get "Outdated
  client!" and "Outdated server!" respectively, every time.
- **SC-003**: 100 clients doing the full handshake and login at the same
  time all get their disconnect message within 2 seconds.
- **SC-004**: Every invalid username example in this spec (empty, 17
  characters, a space, a different name at login) gets "Invalid
  username".
- **SC-005**: Each join attempt that reaches the login request produces
  exactly one `INFO` line with the player's name.

## Assumptions

- **Offline mode only**: Mojang's 1.0 session endpoints no longer work,
  so the server never verifies accounts. Any client can claim any name;
  this is acceptable while nobody can play yet.
- **Protocol version 22** is Minecraft 1.0's, per Principle V; no other
  version is accepted.
- The disconnect messages for a version mismatch copy the vanilla 1.0
  server's wording, so players see familiar text.
- The username rules match what vanilla account names allow (1-16
  letters, digits and underscores).
- The other fields of the login request are read but not used yet.
- The ping's online count stays 0, and `max_players` limits nothing yet:
  nobody remains connected after the login request.
- No new configuration options or command-line flags are needed.
