# Contract: Log Output

## Stream

Every log line goes to **stdout**. Nothing goes to stderr, except clap's
own `--help`, `--version` and usage-error output, which are unchanged.

## Line format

```text
<YYYY-MM-DDTHH:MM:SS.ffffffZ> <LEVEL> [<span>: ]<target>: <message>
```

- The timestamp is in UTC, with microseconds.
- `LEVEL` is one of `ERROR`, `WARN`, `INFO`, `DEBUG` or `TRACE`, in upper
  case and right-aligned to 5 characters (so `INFO` and `WARN` have an
  extra leading space).
- Events inside a connection start with the span `conn{peer=<ip:port>}`
  followed by `: `.
- `target` is the Rust module that emitted the event (e.g. `oxide`,
  `oxide_config`, `oxide::handler::join`), followed by `: `. It is
  printed on every line, so a message can be traced back to its source.
- Fields are separated by single spaces.
- Colour: when stdout is a terminal and `NO_COLOR` is unset or empty,
  the level is coloured (ERROR red, WARN yellow, INFO green, DEBUG blue,
  TRACE purple) and the timestamp, span and target are dimmed with ANSI escape
  codes. Otherwise (file, pipe, service log, or `NO_COLOR` set) there are
  no escape codes at all, and the line is exactly as shown here.
- A message is a single line. The only exception is TOML parse errors,
  whose message includes the parser's multi-line snippet (as in feature
  002).

## Events

Messages below omit the span and target prefixes. The target is the
module that emits each event: `oxide_config` for `created …`, `oxide`
for the rest.

| Level | Message | When |
|-------|---------|------|
| ERROR | `<error>` (e.g. `./config.toml: TOML parse error at line 2, column 8 …`, `server folder f: …`, `failed to bind 127.0.0.1:25565: …`) | Fatal startup error; the process then exits with code 1 |
| WARN | `accept failed: <error>` | `accept()` returned an error; the server keeps running |
| INFO | `created <folder>/config.toml` | Default config written |
| INFO | `listening on <address>:<port>` | Listener bound |
| DEBUG | `ping answered` | Status sent to a `0xFE` client |
| DEBUG | `join refused` | Kick sent to a non-ping client |
| DEBUG | `dropped: <reason>` | Timed out, closed early or I/O error |

`<peer>` is `ip:port`. `TRACE` has no events yet.

## Examples

```text
2026-12-04T15:04:05.120518Z  INFO oxide_config: created ./config.toml
2026-12-04T15:04:05.121044Z  INFO oxide: listening on 127.0.0.1:25565
2026-12-04T15:04:09.877012Z DEBUG conn{peer=127.0.0.1:51234}: oxide: ping answered
2026-12-04T15:04:15.002377Z DEBUG conn{peer=127.0.0.1:51240}: oxide: dropped: timed out
```

```text
2026-12-04T15:05:00.010931Z ERROR oxide: failed to bind 127.0.0.1:25565: Address already in use (os error 98)
```
