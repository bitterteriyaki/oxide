# Research: Stdout Logging

There was nothing marked NEEDS CLARIFICATION. This records the decisions.

## 1. Tracing library

- **Decision**: `tracing` for the macros and spans, and
  `tracing-subscriber` (`default-features = false`,
  `features = ["fmt"]`) for the output. The subscriber is
  `registry()` with:
  - a `reload::Layer<LevelFilter>` as the level filter (§2);
  - `fmt::layer().with_writer(io::stdout)`, with the target (the module
    that emitted the event) left on.

  There is no `EnvFilter`, so `RUST_LOG` is ignored (spec assumption: no
  env var for the level).

  Colour (the `ansi` feature) is switched on with
  `.with_ansi(io::stdout().is_terminal() && !no_color)`, where
  `no_color` means `NO_COLOR` is set and non-empty:
  - on a terminal, the level is coloured and the timestamp and span are
    dimmed;
  - in files, pipes and journald the output is plain text.

  The process-level tests read stdout through a pipe, so they still see
  plain lines. This was added on 2026-12-05 at the user's request; until
  then the build had no `ansi` feature and never used colour.
- **Rationale**:
  - `tracing` is the standard in the tokio ecosystem the server already
    uses.
  - Spans attach context to every event inside them. Each connection
    runs in an `info_span!("conn", %peer)`, so events print as
    `conn{peer=127.0.0.1:51234}: oxide: ping answered` without formatting the
    peer by hand. Later features (login, players, chunks) get the same
    context for free.
  - The default `fmt` output already meets the spec:
    - a UTC ISO 8601 timestamp with microseconds (e.g.
      `2026-12-04T15:04:05.123456Z`), FR-002, as accepted by the user
      on 2026-12-05;
    - the level in upper case, right-aligned to 5 characters;
    - each event formatted into a buffer and written to stdout in one
      call, so lines never interleave (FR-008);
    - write errors ignored, so a closed stdout does not stop the server
      (FR-009, checked by hand).
  - The target says which module emitted a line. With the workspace
    split into crates and handlers, that tells the reader where to look.
    The first version hid it (`.with_target(false)`); it was turned on
    on 2026-12-05 at the user's request.
- **Alternatives considered**:
  - `log` and `env_logger` (the first implementation): smaller, and the
    level can change through a global atomic, but there are no spans, so
    per-connection context is formatted by hand in every message. It was
    replaced on 2026-12-05 at the user's request, while there were only
    a handful of call sites.
  - A custom `FormatEvent`, to keep milliseconds and unpadded levels:
    more code for no user-visible gain. The user accepted microseconds,
    and the padding keeps the columns aligned.

## 2. Applying the level when it comes from the file

- **Decision**: a two-step level through a reload handle:
  1. Right after `Cli::parse()`, `init_logging` builds the subscriber
     with `reload::Layer::new(cli.log_level.unwrap_or_default().into())`
     and returns the `reload::Handle`. The start level is `--log-level`,
     else `info`.
  2. After `oxide_config::load`, `run` calls
     `handle.reload(cli.log_level.unwrap_or(config.logging.level)
     .into())`.
- **Rationale**:
  - `tracing` has no global level switch, and the `reload` layer is its
    built-in way to change a filter after `init()`. It is one extra line
    and a handle passed to `run`.
  - Errors from loading the config are logged at `ERROR`, which passes
    every level, so they are always printed (FR-004).
  - The only `INFO` line during loading ("created config") honours
    `--log-level` because the flag is applied first. Without the flag,
    the start level is `info`. That equals the file's level in this
    case, because a newly created file has `level = "info"`.
- **Alternatives considered**: buffering events until the config is read
  (more code, and lines would be out of order if it crashed); setting up
  the subscriber after loading (errors from loading could not be log
  lines).

## 3. The `Level` type

- **Decision**: in `oxide-config`, `pub enum Level { Error, Warn,
  #[default] Info, Debug, Trace }`. It derives:
  - `Deserialize` with `#[serde(rename_all = "lowercase")]`;
  - `clap::ValueEnum`, so the same type is the flag's value.

  `impl From<Level> for tracing::level_filters::LevelFilter` maps it one
  to one.
- **Rationale**:
  - One type serves the file and the flag, so both accept exactly the
    same values (FR-003, FR-006).
  - It rejects `off` and upper case, as the spec says.
  - serde's error for a bad value lists the allowed variants, and so
    does clap's help and error output.
- **Alternatives considered**:
  - Using `LevelFilter` directly: its parser accepts `off` and is case
    insensitive, which the spec does not want.
  - Keeping clap out of `oxide-config`: the orphan rule stops the binary
    from implementing `ValueEnum` for a type from another crate. The
    workarounds (a mirror enum in `main.rs`, or a string
    `value_parser` plus `FromStr`) are more code than a one-line derive.
    clap is already in the workspace.

## 4. Where each message comes from

| Message | Before | After |
|---------|--------|-------|
| config created | `println!` in `oxide-config::load` | `tracing::info!("created {path}")` |
| listening | `println!` in `run` | `tracing::info!("listening on {addr}")` |
| fatal startup error | `eprintln!("error: {e}")` in `main` | `tracing::error!("{e}")` |
| accept failed | `eprintln!` in `serve` | `tracing::warn!("accept failed: {e}")` |
| per-connection error | `eprintln!("{peer}: {e}")` | `tracing::debug!("dropped: {e}")` in the `conn` span |
| ping/join outcome | none | `tracing::debug!("ping answered")` / `"join refused"` in the `conn` span |

- `handle` returns `io::Result<&'static str>` with the outcome text, and
  the spawned task logs the `Ok` and `Err` cases. That is one line per
  connection (SC-003), and the logic stays in one place.
- Per-connection failures (timeouts, early closes) are normal client
  behaviour, so they go to `DEBUG`, not `WARN`. Otherwise port scanners
  would fill the default output.

## 5. Testing the output

- **Decision**: a process-level integration test,
  `crates/oxide/tests/output.rs`, using `env!("CARGO_BIN_EXE_oxide")`
  and a `tempfile` folder:
  1. a bad `config.toml` gives exit code 1, empty stderr, and exactly one
     stdout line matching
     `^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d\.\d{6}Z ERROR `
     that contains `config.toml`;
  2. a bad `level = "loud"` gives the same, and the line mentions
     `info` (an allowed value).

  The line format is checked by hand, without a regex crate.
- **Rationale**: the format and the stdout/stderr split are the core of
  the spec, and only a real process can show them. Error paths exit by
  themselves, so the test needs no process killing or timing.
  Long-running scenarios (debug lines on ping) go in the quickstart.
- `tempfile` becomes a dev-dependency of `oxide` too.
