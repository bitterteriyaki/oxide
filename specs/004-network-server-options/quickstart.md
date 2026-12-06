# Quickstart: Network and Server Options

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- `python3` to drive the binary and send pings (`nc` is not installed)
- A Minecraft 1.0 client for scenario 6

## Automated checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests should cover the new layout, every invalid example in
[contracts/config-file.md](contracts/config-file.md), the new flags in
[contracts/cli.md](contracts/cli.md), a ping with a custom status, and
the worst-case reply length (research.md §1).

## Scenarios

Build with `cargo build --release`, and let `OXIDE` stand for
`target/release/oxide`. Work in a scratch directory. A "raw ping" means
sending `0xFE` and decoding the reply after its first 3 bytes as
UTF-16BE.

1. **New layout (US1)**: run `$OXIDE` in an empty folder.
   - The created file matches the contract's default contents.
   - The server listens on `127.0.0.1:25565`.
   - A raw ping returns `an oxide server§0§20`.
2. **Old file (US1)**: write `[server]\nport = 25565`. The server exits
   with code 1 and an `ERROR` line naming `config.toml`, the line, and
   the unknown field `port`.
3. **`[network]` (US1)**: set `network.port = 25570`. The server listens
   on 25570, and `--port 25571` overrides it.
4. **MOTD (US2)**:
   - `server.motd = "Survival — season 2"` → a raw ping returns
     `Survival — season 2§0§20`.
   - `--motd Testing` returns `Testing§0§20`, and the file is unchanged.
5. **Max players (US3)**:
   - `server.max_players = 50` → `…§0§50`.
   - `--max-players 100` → `…§0§100`, and the file is unchanged.
6. **Real client at the limits (research.md §1)**: set a 64-character
   ASCII MOTD and `max_players = 2147483647`, then refresh a 1.0 client's
   server list.
   - The entry shows the MOTD and the count. It does not show "Can't
     connect to server".
   - Also check an ordinary MOTD and `max_players = 50` (`0/50`).
7. **Invalid values (US2, US3)**:
   - Each invalid file example exits with code 1 and an `ERROR` line.
   - `--motd "a§b"`, `--max-players 0` and `--max-players abc` each exit
     with code 2.
8. **Unchanged behaviour (FR-010)**: a join attempt still gets
   `Joining is not supported yet`, and at `debug` the ping line is still
   `conn{peer=…}: ping answered`.
