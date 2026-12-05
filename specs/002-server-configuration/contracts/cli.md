# Contract: Command Line

```text
oxide [FOLDER] [--address <IP>] [--port <PORT>]
oxide --help
```

| Argument | Default | Meaning |
|----------|---------|---------|
| `FOLDER` | `.` | Server folder; holds `config.toml`. Created with parents if missing. |
| `--address <IP>` | from file | IP address to listen on, this run only. |
| `--port <PORT>` | from file | TCP port to listen on (1–65535), this run only. |
| `-h`, `--help` | | Print usage and exit. |

The positional argument and the flags can come in any order.

## Output

| Situation | Stream | Text |
|-----------|--------|------|
| Config file created | stdout | `created <folder>/config.toml` |
| Listening | stdout | `listening on <address>:<port>` |
| Startup error | stderr | `error: <message>` (exactly one line, plus the multi-line TOML snippet for parse errors) |

## Exit codes

| Code | When |
|------|------|
| 0 | `--help` |
| 1 | Folder, config file or bind error |
| 2 | Invalid flag value or unknown flag (clap usage error) |

The server runs until it is killed, so a running server has no exit code.

## Examples

```sh
oxide                            # ./config.toml
oxide servers/creative           # servers/creative/config.toml (created)
oxide --port 25570               # file settings, but port 25570
oxide servers/test --address 127.0.0.1 --port 25570
```
