# Implementation Plan: Server Configuration

**Branch**: `002-server-configuration` | **Date**: 2026-12-04 |
**Spec**: [spec.md](spec.md)

**Input**: Feature specification from
`/specs/002-server-configuration/spec.md`

## Summary

Make the listen address and port configurable. The binary takes an
optional server folder (default `.`) and the flags `--address` and
`--port`. It creates the folder if needed, then reads
`<folder>/config.toml`, writing a commented default file first if there
is none. The final settings are: flag, else file, else default.

The work goes into a new `oxide-config` crate (the file format, defaults,
validation, load-or-create) and a small `Cli` struct in the binary. The
protocol crate and the connection handling in `oxide::serve` stay as
they are.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned in `mise.toml`), edition 2024

**Primary Dependencies**:
- `serde` (derive) and `toml` in `oxide-config`
- `clap` (derive) in `oxide`
- `tempfile` as a dev-dependency of `oxide-config`, for load-or-create
  tests

**Storage**: one file, `<server folder>/config.toml`, read once at
startup and written only when it is missing

**Testing**: `cargo test`. Unit tests in `oxide-config` (parse, defaults,
rejections, load-or-create in a temp folder) and in `oxide/src/main.rs`
(argument parsing with `Cli::try_parse_from`); the existing ping
integration tests stay unchanged.

**Target Platform**: Linux, plus anything else Rust and tokio support

**Project Type**: network server (binary) plus libraries

**Performance Goals**: N/A (startup only)

**Constraints**: the simplest code that meets the spec; errors MUST name
the file or option and location (FR-007, SC-003)

**Scale/Scope**: about 80 lines of non-test Rust added

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Notes |
|-----------|--------|-------|
| I. Markdown line length ≤ 80 | PASS | All feature docs are wrapped at 80 columns. |
| II. Questions through AskUserQuestion | PASS | The missing-folder question was asked with the tool. |
| III. No fixed question caps | PASS | No caps were imposed. |
| IV. English feature input | PASS | The spec records the normalized English input. |
| V. One Minecraft version at a time | PASS | No protocol change; still 1.0 only. |
| VI. Accelerated paths with CPU fallback | N/A | No hot workloads. |
| VII. Measured optimization | N/A | Nothing is justified as an optimization. |
| Toolchain pinned in `mise.toml` | PASS | Unchanged. |
| Conventional Commits | PASS | Applies at commit time (`feat:`). |

Post-design re-check (after Phase 1): every gate is unchanged and there
are no violations.

## Project Structure

### Documentation (this feature)

```text
specs/002-server-configuration/
├── plan.md              # This file
├── research.md          # Phase 0 output
├── data-model.md        # Phase 1 output
├── quickstart.md        # Phase 1 output
├── contracts/
│   ├── cli.md           # Command line: positional folder, flags, exit codes
│   └── config-file.md   # config.toml format, defaults, errors
└── tasks.md             # Phase 2 output (/speckit-tasks, not created here)
```

### Source Code (repository root)

```text
Cargo.toml                    # + workspace deps: serde, toml, clap, tempfile,
                              #   oxide-config
crates/
├── oxide-protocol/           # unchanged
├── oxide-config/             # NEW
│   ├── Cargo.toml            # serde (derive), toml; dev: tempfile
│   └── src/
│       ├── lib.rs            # Config, Server, parse(), load()
│       └── default.toml      # config.toml template, embedded via include_str!
└── oxide/
    ├── Cargo.toml            # + oxide-config, clap (derive)
    ├── src/lib.rs            # unchanged (serve)
    ├── src/main.rs           # Cli struct, merge flags, bind, error output
    └── tests/ping.rs         # unchanged
README.md                     # + Configuration section
```

**Structure Decision**: configuration gets its own crate, so the file
format and its rules can be tested without the network code and reused by
later features (world folder, logs). Command-line parsing stays in
`main.rs`, because it only matters to the binary. The flag merge is two
`if let` lines in `main`, with no merge abstraction.

## Complexity Tracking

No constitution violations to justify.
