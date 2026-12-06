# Data Model: Network and Server Options

## Config (crate `oxide-config`)

```text
Config
├── server:  Server   { motd: Motd, max_players: MaxPlayers }
├── network: Network  { address: IpAddr, port: NonZeroU16 }
└── logging: Logging  { level: Level }                  (unchanged)
```

Every table and key is optional; missing ones take their defaults.
Unknown keys or tables in any table are an error.

### `[server]`

| Key | Type | Default | Validation |
|-----|------|---------|------------|
| `motd` | text | `"an oxide server"` | At most 64 characters counted as UTF-16 code units; must not contain `§` or any control character (line breaks, tabs, …); may be empty. |
| `max_players` | integer | `20` | From 1 to 2147483647. |

### `[network]`

| Key | Type | Default | Validation |
|-----|------|---------|------------|
| `address` | IP address | `"127.0.0.1"` | Must parse as an IP address; hostnames are rejected. (moved from `[server]`) |
| `port` | integer | `25565` | 1–65535. (moved from `[server]`) |

### Removed

`server.address` and `server.port` are now unknown keys and are rejected.

## Cli (crate `oxide`)

| Flag | Overrides | Validation |
|------|-----------|------------|
| `--address <IP>` | `network.address` | as `network.address` |
| `--port <PORT>` | `network.port` | as `network.port` |
| `--motd <MOTD>` | `server.motd` | as `server.motd` |
| `--max-players <N>` | `server.max_players` | as `server.max_players` |
| `--log-level <LEVEL>` | `logging.level` | unchanged |

## Effective status reply

```text
reply = status(effective motd, 0, effective max_players)
```

It is built once in `serve`. Its worst-case text length is
64 + 1 + 1 + 1 + 10 = 77 characters (research.md §1).
