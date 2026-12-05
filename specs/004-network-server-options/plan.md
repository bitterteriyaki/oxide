# Implementation Plan: Network and Server Options

**Branch**: `004-network-server-options` | **Date**: 2026-12-05 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from
`/specs/004-network-server-options/spec.md`

## Summary

`oxide-config` changes in three ways:

- `address` and `port` move from `Server` to a new `Network` table;
- `Server` now holds `motd` and `max_players`;
- two validated newtypes, `Motd` and `MaxPlayers`, serve both the file
  (serde `try_from`) and the flags (`FromStr`), so every input source
  gets the same rules.

The binary adds `--motd` and `--max-players` and passes the effective
values to `oxide::serve`. `serve` builds the status reply once and shares
it with each connection, replacing the fixed constants from feature 001.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**: no new ones; `serde`, `toml`, `clap`, `tokio`
and `tracing` as already in the workspace

**Storage**: `config.toml`, whose format changes as described in
[contracts/config-file.md](contracts/config-file.md)

**Testing**: `cargo test`:
- `oxide-config` unit tests for the new tables and for `Motd` and
  `MaxPlayers` validation, including a worst-case reply-length test
  (research.md §1);
- `Cli` tests for the new flags;
- `ping.rs` updated for the new `serve` signature, plus a ping with a
  custom MOTD and maximum.

**Target Platform**: Linux, plus anything else Rust and tokio support

**Project Type**: network server (binary) plus libraries

**Performance Goals**: none new. The reply is built once at startup, not
on every ping.

**Constraints**:
- the server-list reply must stay displayable by a vanilla 1.0 client
  (research.md §1);
- the least code that meets the spec.

**Scale/Scope**: about 60 lines of non-test Rust changed or added

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns. |
| II. Questions through AskUserQuestion | PASS | Both clarifications were asked with the tool. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | Still 1.0 only; the reply is limited to what the 1.0 client shows. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads. |
| VII. Measured optimization | N/A | Building the reply once is a simplification, not a claimed optimization. |
| Toolchain pinned in `mise.toml` | PASS | Unchanged. |
| Conventional Commits | PASS | Applies at commit time (`feat!:`, because old config files break). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/004-network-server-options/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── config-file.md   # New config.toml layout, rules, invalid examples
│   └── cli.md           # --motd, --max-players; --address/--port targets
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
crates/
├── oxide-protocol/           # unchanged (status() already takes motd, max)
├── oxide-config/
│   └── src/
│       ├── lib.rs            # Network (moved), Server { motd, max_players },
│       │                     #   Motd, MaxPlayers
│       └── default.toml      # [server] motd/max_players, [network], [logging]
└── oxide/
    ├── src/lib.rs            # serve(listener, motd, max_players); no consts
    ├── src/main.rs           # --motd, --max-players; network.* for bind
    └── tests/ping.rs         # new serve signature; custom status test
README.md                     # Configuration section: new layout and flags
```

**Structure Decision**: no new crate. The validation lives next to the
options in `oxide-config`, as the address, port and level validation
already does. `oxide-protocol` already takes the MOTD and maximum as
parameters, so it does not change.

## Complexity Tracking

No constitution violations to justify.
