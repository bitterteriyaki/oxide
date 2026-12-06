# Quickstart: Server List Ping

## Prerequisites

- Rust from `mise.toml` (`mise install`)
- A Minecraft 1.0 client (a 1.0 installation in the launcher) for the
  manual checks
- `nc` and `xxd` for the scripted checks

## Automated checks

```sh
cargo test                     # packet bytes + integration test
cargo clippy --all-targets
```

The tests should cover the exact status bytes from
[contracts/protocol.md](contracts/protocol.md), the join kick, a silent
client being dropped, and many simultaneous pings.

## Run

```sh
cargo run --release
# expected: listening on 127.0.0.1:25565
```

## Scripted checks (second terminal)

1. Ping (US1, FR-002):

   ```sh
   printf '\xfe' | nc -q1 localhost 25565 | xxd
   ```

   Expected: the status bytes from the contract, starting `ff 00 14`.

2. Join attempt (US2, FR-004):

   ```sh
   printf '\x02' | nc -q1 localhost 25565 | xxd
   ```

   Expected: `ff`, then the string16 `Joining is not supported yet`.

3. Silent client (edge case, FR-005): `nc localhost 25565` and type
   nothing. The server closes the connection after about 5 s, and a ping
   from another terminal is still answered at the same time.

4. Port in use: start a second instance. It exits with an error naming
   `127.0.0.1:25565`.

## Manual checks with a 1.0 client

1. In Multiplayer, add server `localhost`. The entry shows
   `an oxide server` and `0/20` (SC-001, SC-002).
2. Refresh a few times. It shows the same entry each time.
3. Click "Join Server". The disconnect screen shows
   `Joining is not supported yet` (SC-004).
4. The server is still running and answers the next refresh (SC-005).
