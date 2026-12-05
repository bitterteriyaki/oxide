# Contract: Command Line (after feature 004)

```text
oxide [FOLDER] [--address <IP>] [--port <PORT>] [--motd <MOTD>]
      [--max-players <N>] [--log-level <LEVEL>]
```

| Flag | Overrides | Notes |
|------|-----------|-------|
| `--address <IP>` | `network.address` | Name unchanged; the target key moved. |
| `--port <PORT>` | `network.port` | Name unchanged; the target key moved. |
| `--motd <MOTD>` | `server.motd` | Same rules as the file option. |
| `--max-players <N>` | `server.max_players` | Same rules as the file option. |
| `--log-level <LEVEL>` | `logging.level` | Unchanged. |

The priority is flag, then file, then default. Flags are never written to
`config.toml`.

## Exit codes

Unchanged: 0 for `--help` and `--version`; 1 for a folder, config or
bind error; 2 for an invalid flag value or an unknown flag. For example,
`--motd "a§b"` and `--max-players 0` both exit with code 2, and clap
shows the rule that was broken.

## Examples

```sh
oxide --motd "Testing" --max-players 100
oxide servers/creative --port 25570 --motd "Creative"
```
