# Research: Network and Server Options

The spec asked the plan to verify one assumption, the 1.0 client's limit
on the length of the reply text. It is covered in §1.

## 1. The 1.0 client's limit on the reply text

- **Finding**: the archived protocol documentation for Beta 1.8–1.3
  gives the reply format (`<motd>§<online>§<max>` in a `0xFF` packet,
  with a UTF-16 length prefix counting characters). It does **not**
  state a maximum length, nor what the client does with a longer string
  ([mirror of wiki.vg "Server List Ping"][slp], revision of
  2018-06-15).

  The 1.0 client is commonly believed to read the kick reason with a
  100-character cap, and to fail with "Can't connect to server" above
  it. That comes from memory of the decompiled client and is **not
  confirmed** by any source we could reach.
- **Decision**: design for the 100-character cap, since it is the
  strictest plausible value. Then check with a real 1.0 client in the
  quickstart (scenario 6). The user ran that check on 2026-12-05: the
  77-character worst case shows correctly in a real 1.0 client.
  - The MOTD is limited to 64 UTF-16 code units.
  - `online` is always `0` (1 character).
  - `max_players` is at most 2,147,483,647 (10 characters).
  - Worst case: 64 + 1 + 1 + 1 + 10 = **77 ≤ 100**.

  A unit test builds the worst-case reply and asserts that it is at most
  100 characters, so if a later change raises any limit the test fails.
- **Rationale**: if the true limit is higher, 64 is still a sensible
  MOTD length for the narrow server-list row. If the true limit is 100,
  we are safely below it.
- **Alternatives considered**: computing the MOTD limit from
  `max_players` (which allows a longer MOTD with small player counts,
  but gives a confusing rule); no limit (risks a reply the client cannot
  show).

[slp]: https://mcwikivg.pages.dev/Server_List_Ping.html

## 2. Validated types: `Motd` and `MaxPlayers`

- **Decision**: two newtypes in `oxide-config`:
  - `pub struct Motd(String)`, with `TryFrom<String>` checking that:
    - `s.encode_utf16().count() <= 64`;
    - there is no `§`;
    - there is no `char::is_control` character.

    It derives `Deserialize` with `#[serde(try_from = "String")]`,
    implements `FromStr` (calling `try_from`) for clap, and has
    `as_str()`.
  - `pub struct MaxPlayers(u32)`, with `TryFrom<u32>` accepting
    `1..=2_147_483_647`. It derives `Deserialize` with
    `#[serde(try_from = "u32")]`, implements `FromStr` (parse `u32`,
    then `try_from`), and has `get()`.
  - The errors are plain `String` messages, e.g.
    `motd is longer than 64 characters`,
    `motd must not contain '§'`,
    `motd must not contain control characters`,
    `max_players must be between 1 and 2147483647`.
- **Rationale**:
  - One rule set serves the file and the flags (FR-004, FR-005,
    FR-006).
  - toml wraps the `try_from` error with the file position (FR-009),
    and clap prints it as `invalid value '…' for '--motd <MOTD>': …`
    with exit code 2.
  - Negative numbers and non-integers are already rejected when
    parsing into `u32`.
- **Alternatives considered**:
  - Validating after parsing in `load`: this would lose toml's
    line/column, and the flags would need their own copy of the checks.
  - `NonZeroU32` plus a separate upper check: two places to look
    instead of one type.
  - An `i32` field: it accepts negatives, which then need their own
    check.

## 3. Table layout and the old keys

- **Decision**: `Config { server: Server, network: Network, logging:
  Logging }`.
  - `Network { address, port }` keeps the old types and defaults.
  - `Server { motd, max_players }` is new.

  All tables keep `#[serde(default, deny_unknown_fields)]`.
- **Rationale**: `deny_unknown_fields` on `Server` makes the old
  `server.address` and `server.port` fail with toml's
  `unknown field \`address\`, expected \`motd\` or \`max_players\``
  and their position. This is exactly the clarified behaviour (FR-002),
  with no code.

## 4. Getting the values to the connection loop

- **Decision**: `pub async fn serve(listener: TcpListener, motd: &str,
  max_players: u32)`.
  - `serve` builds `let status: Arc<[u8]> = status(motd, 0,
    max_players).into();` once.
  - Each connection task gets a clone of the `Arc`.
  - `handle` writes `&status` for a ping.
  - The `MOTD`, `ONLINE` and `MAX_PLAYERS` constants are removed.
- **Rationale**: the reply cannot change while the server runs (there
  are no players yet), so building it once is the simplest correct code.
  `oxide` stays independent of the config types by taking plain values.
- **Alternatives considered**:
  - Passing the whole `Config` to `serve`: this couples the network loop
    to the config crate.
  - Rebuilding the reply on every ping: pointless work today. It can
    move back when the player count becomes live.

## 5. Flags

- **Decision**: add `--motd <MOTD>` (`Option<Motd>`) and
  `--max-players <N>` (`Option<MaxPlayers>`) to `Cli`, and merge them
  with the same `if let Some(…)` pattern as `--address` and `--port`.
  `--address` and `--port` now assign to `config.network.*`.
- **Rationale**: same mechanism as features 002 and 003 (FR-006).

## 6. Commit type

- **Decision**: commit as `feat!:` with a `BREAKING CHANGE:` footer
  explaining the `[network]` move.
- **Rationale**: Conventional Commits marks breaking changes that way,
  and old config files stop working.
