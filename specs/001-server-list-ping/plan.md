# Implementation Plan: Server List Ping

**Branch**: `001-server-list-ping` | **Date**: 2026-12-04 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from
`/specs/001-server-list-ping/spec.md`

## Summary

Restart oxide from scratch with a server that does one thing: answer the
Minecraft 1.0 server-list ping with a fixed status (`an oxide server`,
`0/20`). Any other first byte, such as a join attempt, gets a kick packet
with a "joining is not supported yet" message. In both cases the
connection is then closed.

The code is a two-crate Cargo workspace:

- `oxide-protocol`: a library with no dependencies that builds the bytes
  of the one packet we send (`0xFF`). It is pure and unit-tested.
- `oxide`: the binary. A tokio TCP listener with one task per connection,
  reading one byte with a timeout and writing the reply.

See [research.md](research.md) for the decisions behind this.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**: `tokio` (binary crate only). The protocol crate
has no dependencies.

**Storage**: N/A

**Testing**: `cargo test`. Unit tests check exact packet bytes in
`oxide-protocol`, and one integration test in `oxide` talks to a server
bound to an ephemeral port.

**Target Platform**: Linux, plus anything else tokio supports

**Project Type**: network server (binary) plus a protocol library

**Performance Goals**: answer a ping in well under 1 s on a LAN (SC-002),
with 100 simultaneous pings all answered (SC-003)

**Constraints**: vanilla 1.0 client only (protocol 22); fixed values; the
least code and fewest abstractions that meet the spec

**Scale/Scope**: about 100 lines of Rust plus tests

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns. |
| II. Questions through AskUserQuestion | PASS | The one clarification in the spec was asked with the tool. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | Only 1.0 (protocol 22) is spoken; the old code was removed, not kept side by side. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads in this feature. |
| VII. Measured optimization | N/A | Nothing is justified as an optimization. |
| Toolchain pinned in `mise.toml` | PASS | `rust = "1.100.1"` already pinned. |
| Conventional Commits | PASS | Applies at commit time (`feat:`). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/001-server-list-ping/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   └── protocol.md      # Wire contract: what bytes come in and go out
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
Cargo.toml               # [workspace] members = ["crates/*"], resolver 3
crates/
├── oxide-protocol/
│   ├── Cargo.toml       # no dependencies
│   └── src/lib.rs       # constants, string16 encoding, kick(), status()
└── oxide/
    ├── Cargo.toml       # depends on oxide-protocol, tokio
    ├── src/
    │   ├── lib.rs       # serve(listener): accept loop + per-connection task
    │   └── main.rs      # bind 127.0.0.1:25565, print the address, serve()
    └── tests/
        └── ping.rs      # integration: ping, join attempt, silent client
README.md                # what works, how to run
```

**Structure Decision**: a Cargo workspace under `crates/`, with one pure
protocol library and one binary crate. The split puts the wire format
where future versions will extend it and keeps all I/O in the binary.
`oxide` has a small `lib.rs` so the integration test can run `serve` on
an ephemeral port while `main.rs` keeps the fixed port from FR-001.
Nothing else is split out (no config, no net or codec crates) until a
feature needs it.

## Complexity Tracking

No constitution violations to justify.
