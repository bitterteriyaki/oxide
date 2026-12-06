# Implementation Plan: Login Keep-Alive

**Branch**: `006-login-keep-alive` | **Date**: 2026-12-05 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/006-login-keep-alive/spec.md`

## Summary

A client that passes every join check of feature 005 is no longer kicked.
Instead:

1. The server sends the login acceptance (`0x01`) with fixed world facts
   and `max_players` capped at 127, and logs `Steve joined` at `INFO`.
2. The connection enters a play loop: a keep-alive (`0x00`) goes out
   every second; the client's keep-alives are read and ignored.
3. The loop ends on the client's disconnect (`0xFF`), a closed or broken
   connection, 60 seconds without a whole packet, or an unexpected packet
   or malformed data. Each ends with one `INFO` line `Steve left: <why>`.

`oxide-protocol` gains the acceptance and keep-alive encoders,
`oxide-net` a reader for the packets a waiting client sends, and the
server a `handler/play.rs` loop built on `tokio::select!` over split
halves (research.md §6).

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**: no new external ones. `oxide-net` keeps only
`io-util`; the `oxide` crate already has `time`, `macros` and `net`.
`oxide`'s dev-dependency on tokio gains `test-util` for the paused clock.

**Storage**: N/A

**Testing**: `cargo test` (research.md §9):
- byte-exact encoder tests in `oxide-protocol`;
- in-memory reader tests in `oxide-net`;
- unit tests of the play loop on `tokio::io::duplex` with a paused
  clock, covering every way the loop ends;
- `crates/oxide/tests/join.rs` over real sockets: the happy path ends in
  the acceptance and keep-alives, 100 parallel joins, refusals unchanged.

**Target Platform**: Linux, plus anything else Rust and tokio support

**Project Type**: network server (binary) plus libraries

**Performance Goals**: 100 joined clients each get a keep-alive at least
every 5 seconds (SC-004); one task per connection, as today

**Constraints**:
- byte-exact with the vanilla 1.0 client (research.md §1);
- reads must survive a keep-alive tick in the middle of a packet
  (research.md §6);
- untrusted string lengths bounded before any allocation (reason ≤ 100);
- the least code that meets the spec.

**Scale/Scope**: about 150 lines of non-test Rust

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns, except table rows. |
| II. Questions through AskUserQuestion | PASS | No questions were needed. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | Only protocol 22; the acceptance uses the 1.0 layout. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads. |
| VII. Measured optimization | N/A | No optimization is claimed. |
| Vanilla clients, no mods | PASS | Layout from the earlier implementation a real 1.0 client joined; confirmed again by quickstart scenario 1. |
| Conventional Commits | PASS | Applies at commit time (`feat:`). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/006-login-keep-alive/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── protocol.md      # Acceptance, keep-alive and disconnect bytes
│   └── log-output.md    # joined / left lines
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
crates/
├── oxide-protocol/
│   └── src/
│       ├── lib.rs        # + LoginAccept, login_accept(), keep_alive()
│       └── id.rs         # + KEEP_ALIVE; LOGIN now both directions
├── oxide-net/
│   └── src/lib.rs        # + PlayPacket, read_play_packet(),
│                         #   read_string16(max)
├── oxide-config/         # unchanged
└── oxide/
    ├── Cargo.toml        # dev: tokio test-util
    ├── src/lib.rs        # serve(): encodes the acceptance once
    ├── src/handler/
    │   ├── mod.rs        # handle() passes the acceptance to join
    │   ├── join.rs       # passing login → acceptance, "joined", play
    │   └── play.rs       # new: keep-alive loop, idle timeout, "left"
    ├── tests/ping.rs     # unchanged
    └── tests/join.rs     # happy path and load test updated
README.md                 # Status: players stay connected
```

**Structure Decision**: no new crate. Each piece goes where feature 005
put its kind: encoders in `oxide-protocol`, readers in `oxide-net`, the
flow and its logs in the server. `play.rs` is generic over the stream
halves so its timing is unit-testable without sockets.

## Complexity Tracking

No constitution violations to justify.
