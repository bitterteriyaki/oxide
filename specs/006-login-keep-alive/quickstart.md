# Quickstart: Login Keep-Alive

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- `python3` to send raw packets (`nc` is not installed)
- A Minecraft 1.0 client for scenarios 1 and 2

## Automated checks

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

The tests should cover every row of the "After the acceptance" table in
[contracts/protocol.md](contracts/protocol.md), the exact acceptance
bytes, and the 100-parallel-join case.

## Scenarios

Build with `cargo build --release` and run `target/release/oxide` in a
scratch folder. A "scripted client" sends the bytes from
[contracts/protocol.md](contracts/protocol.md) and decodes what comes
back. Log lines are those of
[contracts/log-output.md](contracts/log-output.md).

1. **Real client stays (US1, SC-001, SC-002)**: add `localhost` to a 1.0
   client's server list and click "Join Server".
   - "Downloading terrain..." appears within about a second.
   - The client is still on that screen 5 minutes later.
   - The log has `<name> joined` and no `left` line yet. A
     `left: unexpected packet` line here would mean the client sends
     something research.md §3 did not expect.
2. **Real client leaves (US2)**: from scenario 1, press Esc and choose
   "Disconnect" (or close the game). The log has one `<name> left: quit`
   (or `connection lost` when the game is killed).
3. **Keep-alives, scripted (US1)**: handshake and log in as `Steve`. The
   acceptance arrives (bytes as in the contract), then one keep-alive
   about every second with ids 1, 2, 3, …
4. **Leaving, scripted (US2)**: after logging in, send `FF` +
   `string16("bye")`: `left: quit`. Close the socket instead:
   `left: connection lost`. Send `03`: `left: unexpected packet 0x03`.
5. **Timeout (US2, SC-005)**: log in, read but send nothing. The server
   closes the connection about 60 seconds later and logs
   `left: timed out`.
6. **Load (SC-004)**: 100 scripted clients log in at once and stay for
   30 seconds; each receives a keep-alive at least every 5 seconds.
7. **Unchanged (FR-011)**: versions 21 and 23, invalid names and a raw
   ping behave as in feature 005; the ping still shows 0 players.
