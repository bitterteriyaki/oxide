# Contract: `config.toml` (layout after feature 004)

Location: `<server folder>/config.toml`. Format: TOML. This replaces the
layout from features 002 and 003.

## Default contents

Written when the file is missing. The source of truth is
`crates/oxide-config/src/default.toml`, embedded in the binary; parsing
it MUST give the defaults (a unit test checks this). The comments follow
the template's current style: lower case and no final period.

```toml
# oxide server configuration

[server]
# description shown in the server list (up to 64 characters, no §)
motd = "an oxide server"

# maximum player count shown in the server list (1-2147483647)
max_players = 20

[network]
# ip address to listen on
address = "127.0.0.1"

# tcp port to listen on (1-65535)
port = 25565

[logging]
# minimum level of messages to print: error, warn, info, debug or trace
level = "info"
```

## Options

See [data-model.md](../data-model.md) for types, defaults and validation.

## Valid examples

```toml
[server]
motd = "Survival — season 2"   # max_players stays 20, network defaults
```

```toml
[server]
motd = ""                       # blank description is allowed
max_players = 2147483647
```

## Invalid examples (startup stops, `ERROR` line, exit code 1)

| File content | Why |
|--------------|-----|
| `[server]` + `address = "127.0.0.1"` | old key, now unknown (moved to `[network]`) |
| `[server]` + `port = 25565` | old key, now unknown (moved to `[network]`) |
| `[server]` + `motd = "a§b"` | contains `§` |
| `[server]` + `motd = "line\nbreak"` | control character |
| `[server]` + a 65-character `motd` | longer than 64 characters |
| `[server]` + `max_players = 0` | below 1 |
| `[server]` + `max_players = -5` | negative |
| `[server]` + `max_players = 2147483648` | above 2147483647 |
| `[server]` + `max_players = "20"` | not an integer |
| `[network]` + `port = 0` | port out of range (unchanged rule) |

The error message starts with the file path, followed by the parser's
message, which includes the line and column (as in features 002 and 003).
