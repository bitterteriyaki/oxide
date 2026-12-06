# Contract: Log Lines for Joined Players

Format and levels are those of feature 003
([log-output.md](../../003-stdout-logging/contracts/log-output.md)).
Every line below is inside the connection's span,
`conn{peer=<ip:port>}: `, followed by the emitting module
(`oxide::handler::join` or `oxide::handler::play`). The tables omit both
prefixes.

## `INFO`: one when the login is accepted, one when the player leaves

| Event | Message |
|-------|---------|
| login accepted | `Steve joined` |
| client sent `0xFF` | `Steve left: quit` |
| end of stream, reset or failed write | `Steve left: connection lost` |
| 60 s without a whole packet | `Steve left: timed out` |
| unknown packet id | `Steve left: unexpected packet 0x03` |
| bad reason length or UTF-16 | `Steve left: malformed data (<error>)` |

`Steve joined` replaces feature 005's
`Steve tried to join: joining is not supported yet`. The refusal lines
of feature 005 are unchanged.

## `DEBUG`

- `disconnect reason "disconnect.quitting"` before `left: quit`, with
  `Debug` quoting so the client cannot forge log lines.
- The per-connection outcome line becomes `player left` for joined
  players; the other outcomes are unchanged.
- Keep-alives are not logged.

## Example (default level `info`)

```text
2026-12-05T18:00:01.120344Z  INFO conn{peer=127.0.0.1:51234}: oxide::handler::join: Steve joined
2026-12-05T18:04:12.008117Z  INFO conn{peer=127.0.0.1:51234}: oxide::handler::play: Steve left: quit
```
