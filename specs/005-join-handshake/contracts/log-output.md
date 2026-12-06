# Contract: Log Lines for Join Attempts

Format and levels are those of feature 003
([log-output.md](../../003-stdout-logging/contracts/log-output.md)).
Every line below is inside the connection's span, shown as
`conn{peer=<ip:port>}: `, followed by the emitting module: lines from
the join checks have the target `oxide::handler::join`, and the
`dropped: …` and outcome lines have `oxide`. The tables omit both
prefixes.

## `INFO`: one per login request read

| Outcome | Message |
|---------|---------|
| all checks pass | `Steve tried to join: joining is not supported yet` |
| version < 22 | `Steve refused: outdated client (protocol 21)` |
| version > 22 | `Steve refused: outdated server (protocol 23)` |
| name differs | `Steve refused: login name "Alex" differs from handshake` |
| login name empty or longer than 16 | `Steve refused: invalid login name` |

The login name in the last row is shown with `Debug` quoting, so control
characters cannot forge log lines.

## `DEBUG`

- `handshake from Steve` after a valid handshake is answered.
- `invalid username` when the handshake name fails the rule (the name
  itself is not printed, since it may hold anything).
- `dropped: <error>` for timeouts, malformed data and unexpected packets,
  as today.
- The existing per-connection outcome line (`ping answered`,
  `join refused`, …) stays.

## Example (default level `info`)

```text
2026-12-05T18:00:01.120344Z  INFO conn{peer=127.0.0.1:51234}: oxide::handler::join: Steve tried to join: joining is not supported yet
```
