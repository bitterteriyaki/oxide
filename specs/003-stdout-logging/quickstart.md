# Quickstart: Stdout Logging

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- `python3`, to drive the binary and send pings (`nc` is not installed)

## Automated checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

`crates/oxide/tests/output.rs` runs the real binary and checks that a
startup error is one `ERROR` line on stdout, that stderr is empty, and
that the exit code is 1.

## Scenarios

Build with `cargo build --release`, and let `OXIDE` stand for
`target/release/oxide`. Work in a scratch directory. Line formats are in
[contracts/log-output.md](contracts/log-output.md).

1. **Default start (US1)**: run `$OXIDE` in an empty folder.
   - stdout shows two `INFO` lines, `created ./config.toml` and
     `listening on 127.0.0.1:25565`.
   - stderr is empty.
   - The new file has the `[logging]` table from
     [contracts/config-and-cli.md](contracts/config-and-cli.md).
   - A ping prints nothing at `info` (SC-002).
2. **Fatal errors (US1)**: try a bad `config.toml`, a busy port, and a
   file passed as the folder. Each one prints a single `ERROR` line on
   stdout, nothing on stderr, and exits with code 1.
3. **Old config (US2)**: a file with only `[server]` starts at `info`,
   and the file is unchanged.
4. **Debug from the file (US2)**: set `level = "debug"` and restart.
   - A ping logs `DEBUG conn{peer=<peer>}: oxide: ping answered`.
   - A `0x02` byte logs `DEBUG conn{peer=<peer>}: oxide: join refused`.
   - A silent client logs `DEBUG conn{peer=<peer>}: oxide: dropped: timed out`
     after 5 s.
5. **Quiet (US2)**: set `level = "warn"`. A normal start prints nothing.
6. **Bad level (US2)**: `level = "loud"` gives an `ERROR` line naming
   the file, the line and the allowed values, with exit code 1.
7. **Flag (US3)**:
   - With `level = "info"`, `$OXIDE --log-level debug` prints debug lines
     for pings, and the file is unchanged.
   - `--log-level warn` in a new folder does not print
     `INFO created …`.
8. **Bad flag (US3)**: `--log-level loud` exits with code 2 and lists
   the allowed values. `--help` shows `--log-level` with its values.
9. **Burst (SC-005)**: at `debug`, 100 simultaneous pings give 100 whole
   `ping answered` lines.
10. **Colour**: run `$OXIDE` in a terminal, and the level is coloured.
    `$OXIDE | cat` and `NO_COLOR=1 $OXIDE` print no escape codes.
