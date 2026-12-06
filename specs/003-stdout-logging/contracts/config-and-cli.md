# Contract: Config and CLI Additions

These extend the contracts of feature 002
([cli.md](../../002-server-configuration/contracts/cli.md),
[config-file.md](../../002-server-configuration/contracts/config-file.md)).

## `config.toml`

The default contents written on first start become (source of truth:
`crates/oxide-config/src/default.toml`):

```toml
# oxide server configuration

[server]
# ip address to listen on
address = "127.0.0.1"

# tcp port to listen on (1-65535)
port = 25565

[logging]
# minimum level of messages to print: error, warn, info, debug or trace
level = "info"
```

Invalid examples (startup stops with an `ERROR` line, exit code 1):

| File content | Why |
|--------------|-----|
| `[logging]` + `level = "loud"` | not a level |
| `[logging]` + `level = "INFO"` | upper case is not accepted |
| `[logging]` + `level = "off"` | `off` is not a level |
| `[logging]` + `lvl = "info"` | unknown key |

## Command line

```text
oxide [FOLDER] [--address <IP>] [--port <PORT>] [--log-level <LEVEL>]
```

| Argument | Default | Meaning |
|----------|---------|---------|
| `--log-level <LEVEL>` | from file | `error`, `warn`, `info`, `debug` or `trace`, this run only |

`--log-level` with any other value is a clap usage error: it exits with
code 2 and lists the allowed values. `--help` lists the possible values.
