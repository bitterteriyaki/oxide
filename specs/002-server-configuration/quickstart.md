# Quickstart: Server Configuration

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- `python3` for the port checks (`nc` is not installed on the dev
  machine)

## Automated checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests should cover parsing, defaults, the rejections listed in
[contracts/config-file.md](contracts/config-file.md), load-or-create in a
temp folder, and argument parsing from [contracts/cli.md](contracts/cli.md).

## Scenarios

Build once with `cargo build --release`, and let `OXIDE` stand for
`target/release/oxide`. Work in a scratch directory.

1. **First start (US1)**: run `$OXIDE` in an empty folder.
   - It prints `created ./config.toml` and `listening on 127.0.0.1:25565`.
   - The file matches the default contents in the contract.
2. **Edit and restart (US1)**: set `port = 25570` and restart. It prints
   `listening on 127.0.0.1:25570`. The file is unchanged byte for byte.
3. **Bad file (US1)**: try each invalid example from the contract.
   - Each one prints one `error: ./config.toml: …` with line and column.
   - The exit code is 1.
   - Nothing listens.
4. **Folder argument (US2)**:
   - `$OXIDE a/b/c` creates `a/b/c/config.toml`.
   - Run it again: the file is reused.
   - `touch f; $OXIDE f` gives `error: server folder f: …` and exit
     code 1.
5. **Flags (US3)**:
   - `$OXIDE --port 25571` prints `listening on 127.0.0.1:25571`, and
     `config.toml` is unchanged.
   - `$OXIDE --address 127.0.0.1` uses the port from the file.
   - In a new folder, `$OXIDE new --port 25572` creates a file with
     `port = 25565` but listens on 25572.
6. **Bad flags (US3)**: `--port abc`, `--port 0` and `--bogus` each
   print usage and exit with code 2. `--help` exits with code 0.
7. **Side by side (SC-005)**: `$OXIDE s1 --port 25580` and
   `$OXIDE s2 --port 25581` run together, and both answer a ping.
8. **Ping unchanged (FR-011)**: on the chosen port, the 001 ping check
   still returns `an oxide server§0§20`.
