# 🦀 Oxide

A Minecraft server written in Rust.

Oxide aims to be a fast Minecraft server that unmodified vanilla clients
can join. It starts at **Minecraft 1.0** (protocol version 22) and moves
up release by release until it reaches 26.3. Heavy work, starting with
chunk generation, is meant to run on SIMD or the GPU. A CPU fallback gives
identical results on machines without a GPU, and every optimization comes
with a benchmark that proves it.

## 📊 Status

Working today:

- Server-list ping: a 1.0 client lists the server as online, with the
  configured message of the day and player limit (`0/20` by default)
- Configuration through `config.toml` and command-line flags, with one
  folder per server
- Logging to stdout with a configurable level
- Join handshake in offline mode (no account check): the server checks
  the client's protocol version and username. Wrong versions get
  `Outdated client!` or `Outdated server!`, and invalid names get
  `Invalid username`
- Login: a client that passes the checks logs in and stays connected.
  The server sends keep-alives and logs when the player joins and leaves

Not there yet: the world. A client that logs in waits on "Downloading
terrain..." for good. Spawning, chunks, gameplay and everything else are
still to come.

## 🚀 Running

With [mise](https://mise.jdx.dev), `mise install` sets up the Rust
toolchain from `mise.toml`.

```sh
cargo run --release              # server folder: the current directory
cargo run --release -- my-server # server folder: ./my-server
```

By default the server listens on `127.0.0.1:25565`, so only this machine
can join. Add `localhost` to the server list of a Minecraft **1.0** client
(create a 1.0 installation in the launcher). To accept players from other
machines, use `--address 0.0.0.0` or set `address` in `config.toml`.

## ⚙️ Configuration

```text
oxide [FOLDER] [--address <IP>] [--port <PORT>] [--motd <MOTD>]
      [--max-players <N>] [--log-level <LEVEL>]
```

`FOLDER` is the server folder (default: the current directory). It is
created if missing. On first start oxide writes `FOLDER/config.toml` with
the defaults:

```toml
# oxide server configuration

[server]
# description shown in the server list (up to 64 characters, no §)
motd = "an oxide server"

# maximum player count shown in the server list (1-2147483647)
max_players = 20

[network]
# ip address to listen on (0.0.0.0 for every interface)
address = "127.0.0.1"

# tcp port to listen on (1-65535)
port = 25565

[logging]
# minimum level of messages to print: error, warn, info, debug or trace
level = "info"
```

Missing keys fall back to these defaults. Unknown keys and invalid values
stop the server with an error pointing at the line. The MOTD may be up to
64 characters and must not contain `§` or control characters; it and
`max_players` are what the server list shows.

`--address`, `--port`, `--motd`, `--max-players` and `--log-level`
override the file for one run, without changing it. Priority: flags,
then `config.toml`, then defaults. Run `oxide --help` for usage.

### 📝 Logging

All output goes to stdout, one line per message:

```text
2026-12-04T15:04:05.121044Z  INFO oxide: listening on 127.0.0.1:25565
2026-12-04T15:04:09.877012Z DEBUG conn{peer=127.0.0.1:51234}: oxide: ping answered
```

The timestamp is in UTC, and each line names the module that wrote it.
`logging.level` (or `--log-level`) chooses the minimum level printed:
`error`, `warn`, `info` (default), `debug` or `trace`. At `debug`, every
client connection logs one line with its outcome. Errors are always
printed.

On a terminal the level is coloured. When the output goes to a file, a
pipe or a service log, or when `NO_COLOR` is set, it is plain text.

## 🗂️ Layout

- `crates/oxide-config`: `config.toml` format, defaults, validation and
  loading
- `crates/oxide-protocol`: the 1.0 wire format (packet encoding,
  constants, username rule), with no dependencies
- `crates/oxide-net`: reading packets from a connection (async, works on
  any byte stream)
- `crates/oxide`: the server binary (command line, logging, TCP
  listener, one task per connection)

## 🛠️ Development

```sh
cargo test
cargo clippy --all-targets -- -D warnings
```

The specs for each feature (spec, plan, tasks) live in `specs/`, and the
project's rules in `.specify/memory/constitution.md`.

## 📄 License

[MIT](LICENSE)
