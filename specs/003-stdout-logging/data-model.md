# Data Model: Stdout Logging

## Level (crate `oxide-config`)

| Value (file and flag) | Printed as | Shows |
|-----------------------|------------|-------|
| `error` | `ERROR` | errors only |
| `warn` | `WARN` | + warnings |
| `info` (default) | `INFO` | + startup info |
| `debug` | `DEBUG` | + one line per connection |
| `trace` | `TRACE` | + everything (nothing is logged at trace yet) |

Validation: "lower case; any other value (including `off` and upper case)
is rejected".

## Config additions

| Key | Type | Default | Validation |
|-----|------|---------|------------|
| `logging.level` | Level | `info` | One of `error`, `warn`, `info`, `debug`, `trace`. |

`Config` becomes `{ server: Server, logging: Logging }`, and
`Logging { level: Level }` uses the same `#[serde(default,
deny_unknown_fields)]` rules as `Server`. A file without `[logging]` is
valid.

## Cli additions

| Argument | Type | Default | Notes |
|----------|------|---------|-------|
| `--log-level <LEVEL>` | Level | none | Overrides `logging.level` for this run. |

## Effective level

```text
start level = --log-level ?? info                       (before load)
final level = --log-level ?? config.logging.level ?? info (after load)
```

`ERROR` passes every level, so load errors always print.

## Log line

```text
<timestamp> <LEVEL> [<span>: ]<target>: <message>
2026-12-04T15:04:05.123456Z  INFO oxide: listening on 127.0.0.1:25565
2026-12-04T15:04:09.877012Z DEBUG conn{peer=127.0.0.1:51234}: oxide: ping answered
```

The timestamp is UTC, ISO 8601, with microseconds and a trailing `Z`.
The level is right-aligned to 5 characters, followed by one space. Events
inside a connection are prefixed with the span, `conn{peer=<ip:port>}: `.
Every line then names the emitting module (the `tracing` target), such
as `oxide: ` or `oxide_config: `.
On a terminal the level is coloured and the timestamp and span are
dimmed (the target too), unless `NO_COLOR` is set. Anywhere else the line is plain text.
