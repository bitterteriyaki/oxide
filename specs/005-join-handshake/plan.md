# Implementation Plan: Join Handshake

**Branch**: `005-join-handshake` | **Date**: 2026-12-05 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/005-join-handshake/spec.md`

## Summary

A connection whose first byte is `0x02` (handshake) now goes through a
short login exchange instead of being refused at once:

1. Read the username. If it is invalid, kick with "Invalid username".
2. Otherwise reply with the offline-mode handshake (`0x02`, `"-"`).
3. Read the login request (`0x01`): protocol version, username and 16
   placeholder bytes.
4. Kick with the first failing check: "Outdated client!" or "Outdated
   server!", then "Invalid username"; if everything passes, "Joining is
   not supported yet". Log one `INFO` line.

`oxide-protocol` gains the new packet IDs, `PROTOCOL_VERSION = 22`, the
offline handshake reply and the username rule. It stays dependency-free
and does only encoding. A new crate, `oxide-net`, reads packets from any
async byte stream (`read_username`, `read_login_request`). The join flow
(checks, kicks, logs) lives in a new `crates/oxide/src/join.rs`.

Updated during implementation (2026-12-05): the reading first lived in
`join.rs`; at the user's request it moved to the new `oxide-net` crate
(research.md §3).

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**: no new external ones. The workspace `tokio`
entry no longer sets features; each crate lists its own (`oxide-net`
needs only `io-util`).

**Storage**: N/A

**Testing**: `cargo test`:
- `oxide-protocol` unit tests: exact bytes of the handshake reply, and
  the username rule (valid and invalid examples from the spec);
- `oxide-net` unit tests on in-memory input: names, bad lengths
  consumed, truncated and invalid UTF-16, whole login requests, wrong
  packet id;
- a new integration test file `crates/oxide/tests/join.rs` that drives
  the server with raw bytes: the happy path, versions 21 and 23, invalid
  usernames (handshake and login mismatch), unexpected packet after the
  handshake, silence after the handshake, and 100 parallel joins;
- the existing `ping.rs` tests must pass unchanged, except
  `join_attempt_is_kicked`, which sends `0x02` today and moves to another
  first byte (research.md §6).

**Target Platform**: Linux, plus anything else Rust and tokio support

**Project Type**: network server (binary) plus libraries

**Performance Goals**: 100 parallel joins answered within 2 seconds
(SC-003); one task per connection, as today

**Constraints**:
- byte-exact with the vanilla 1.0 client (research.md §1);
- no allocation driven by an untrusted length before it is checked
  (research.md §4);
- the least code that meets the spec.

**Scale/Scope**: about 100 lines of non-test Rust

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns. |
| II. Questions through AskUserQuestion | PASS | The scope question was asked with the tool. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | Only protocol 22 is accepted; other versions get the vanilla mismatch messages. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads. |
| VII. Measured optimization | N/A | No optimization is claimed. |
| Vanilla clients, no mods | PASS | Wire format taken from the earlier implementation that a real 1.0 client joined (research.md §1). |
| Conventional Commits | PASS | Applies at commit time (`feat:`). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/005-join-handshake/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── protocol.md      # Handshake, login request and kick bytes
│   └── log-output.md    # New INFO lines
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
crates/
├── oxide-protocol/
│   └── src/
│       ├── lib.rs        # PROTOCOL_VERSION, MAX_USERNAME_LEN,
│       │                 #   handshake_offline(), is_valid_username()
│       └── id.rs         # all packet IDs (id::LOGIN, id::HANDSHAKE, …)
├── oxide-net/            # new: read_username, read_login_request
├── oxide-config/         # unchanged
└── oxide/
    ├── src/lib.rs        # serve(): accept loop, one task per connection
    ├── src/handler/
    │   ├── mod.rs        # handle(): first byte → ping, join or kick;
    │   │                 #   timed(), READ_TIMEOUT, JOIN_REFUSED
    │   └── join.rs       # new: the join flow (checks, kicks, logs)
    ├── tests/ping.rs     # join_attempt_is_kicked uses another first byte
    └── tests/join.rs     # new: raw-byte join scenarios
README.md                 # Status: handshake and login check
```

**Structure Decision**: one new crate, `oxide-net`, for reading packets.
`oxide-protocol` keeps its rule of encoding only, with no I/O and no
dependencies, and it gains the username rule because it is a protocol
fact. Async reading needs tokio, so it lives in `oxide-net`, generic over
`AsyncRead` so it is unit-testable without sockets; later packets and
connection state go there too. The server crate keeps only the flow.

## Complexity Tracking

No constitution violations to justify.
