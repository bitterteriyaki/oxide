# Quickstart: Join Handshake

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- `python3` to send raw packets (`nc` is not installed)
- A Minecraft 1.0 client for scenario 1

## Automated checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests should cover every row of
[contracts/protocol.md](contracts/protocol.md) and the 100-parallel-join
case (SC-003).

## Scenarios

Build with `cargo build --release` and run `target/release/oxide` in a
scratch folder. A "scripted client" sends the bytes from
[contracts/protocol.md](contracts/protocol.md) and decodes what comes
back.

1. **Real client (US1, SC-001)**: add `localhost` to a 1.0 client's
   server list and click "Join Server".
   - The disconnect screen shows "Joining is not supported yet" within
     about a second.
   - The server log has one `INFO` line:
     `<name> tried to join: joining is not supported yet`.
2. **Happy path, scripted (US1)**: handshake `Steve` gets `02 00 01 00
   2D`; a login request with version 22 and `Steve` gets the kick
   "Joining is not supported yet".
3. **Versions (US2, SC-002)**: login with 21 gets "Outdated client!"; 23
   gets "Outdated server!". Each logs an `INFO` line with the version.
4. **Usernames (US3, SC-004)**:
   - handshakes with an empty name, a 17-character name and `"a b"` each
     get "Invalid username" and no handshake reply;
   - handshake `Steve`, then login `Alex`, gets "Invalid username".
5. **Drops (edge cases)**: after a valid handshake, send nothing for 6
   seconds, or send `0xFF`: the connection closes with no further bytes,
   and at `--log-level debug` a `dropped:` line appears.
6. **Load (SC-003)**: 100 scripted clients do the happy path at once and
   all get their kick within 2 seconds.
7. **Unchanged (FR-010)**: a raw ping still returns
   `an oxide server§0§20`; a first byte `0x01` still gets "Joining is not
   supported yet".
