# Implementation Plan: Stdout Logging

**Branch**: `003-stdout-logging` | **Date**: 2026-12-04 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/003-stdout-logging/spec.md`

## Summary

All server output moves from `println!` and `eprintln!` to `tracing`
events. `tracing-subscriber`'s `fmt` layer writes them to stdout as
`<UTC timestamp, µs> <LEVEL> <target>: <message>`, and each connection
runs in a `conn{peer=…}` span.

`oxide-config` gets a `[logging]` table with `level` (a 5-value `Level`
enum, default `info`), and the binary gets `--log-level`. The level is
applied in two steps through a `reload` layer, so that messages logged
while the config loads obey the flag:

1. The subscriber starts at `--log-level` or `info` before the config is
   loaded.
2. After loading, the reload handle narrows it to flag, else file, else
   default.

The connection loop logs one `DEBUG` line per connection with its
outcome.

The first implementation used `log` and `env_logger`. It was replaced by
`tracing` on 2026-12-05 (research.md §1).

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**:
- `tracing` 0.1: events and spans, used by `oxide-config` and `oxide`
- `tracing-subscriber` 0.3 with `default-features = false` and
  `features = ["ansi", "fmt"]`: the output, in the binary only. It gives
  UTC timestamps with microseconds, and colour only on a terminal without
  `NO_COLOR` (research.md §1). There is no `EnvFilter` and no `log`
  bridge.
- `clap` is now also used by `oxide-config`, for `Level`'s `ValueEnum`
  derive (see research.md §3)

**Storage**: N/A (stdout only)

**Testing**: `cargo test`:
- unit tests in `oxide-config` for parsing the level;
- `Cli` tests in `main.rs` for `--log-level`;
- a new process-level integration test,
  `crates/oxide/tests/output.rs`, which runs the real binary
  (`CARGO_BIN_EXE_oxide`) and checks stdout, stderr, the line format
  and the exit code.

**Target Platform**: Linux, plus anything else Rust and tokio support

**Project Type**: network server (binary) plus libraries

**Performance Goals**: logging must not slow pings. Below the level, a
`debug!` call is skipped by `tracing`'s cached callsite check. Each
connection also enters one span, and at `debug` there is one write per
connection.

**Constraints**:
- stdout only, nothing on stderr except clap usage errors;
- lines must not interleave (FR-008);
- a write failure must not crash the server (FR-009);
- the least code that meets the spec.

**Scale/Scope**: about 40 lines of non-test Rust changed or added

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns. |
| II. Questions through AskUserQuestion | PASS | Both clarifications were asked with the tool. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | No protocol change. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads. |
| VII. Measured optimization | N/A | Nothing is justified as an optimization. |
| Toolchain pinned in `mise.toml` | PASS | Unchanged. |
| Conventional Commits | PASS | Applies at commit time (`feat:`). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/003-stdout-logging/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── log-output.md    # Line format, levels, which events log what
│   └── config-and-cli.md # [logging] table and --log-level additions
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
Cargo.toml                    # + workspace deps: tracing, tracing-subscriber
crates/
├── oxide-protocol/           # unchanged
├── oxide-config/
│   ├── Cargo.toml            # + tracing, clap
│   └── src/
│       ├── lib.rs            # + Logging, Level; "created" via tracing::info!
│       └── default.toml      # + [logging] level = "info"
└── oxide/
    ├── Cargo.toml            # + tracing, tracing-subscriber
    ├── src/lib.rs            # eprintln! → warn!/debug!; outcome per conn
    ├── src/main.rs           # init logger, --log-level, error! on failure
    └── tests/
        ├── ping.rs           # unchanged
        └── output.rs         # NEW: runs the binary, checks stdout/stderr
README.md                     # + logging in the Configuration section
```

**Structure Decision**: there is no new crate. Setting up the logger
takes about 10 lines in `main.rs`, and the level type belongs with the
other settings in `oxide-config`. A separate logging crate would hold
almost nothing.

## Complexity Tracking

No constitution violations to justify.
