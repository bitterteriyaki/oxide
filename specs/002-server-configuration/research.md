# Research: Server Configuration

There was nothing marked NEEDS CLARIFICATION. This records the decisions.

## 1. Command-line parsing

- **Decision**: `clap` 4 with the derive API: a `Cli` struct with
  `folder: PathBuf` (positional, `default_value = "."`),
  `address: Option<IpAddr>` (`--address`) and `port: Option<NonZeroU16>`
  (`--port`).
- **Rationale**: one struct gives `--help`, usage on error, value
  validation and exit codes (FR-009) with no hand-written code. clap
  parses `IpAddr` and `NonZeroU16` through `FromStr`.
- **Alternatives considered**: hand-rolled `std::env::args` (needs help,
  usage and error code written by hand: more code, more bugs); `lexopt`
  or `pico-args` (small, but still need manual help text).

## 2. Config file format and parsing

- **Decision**: `serde` and `toml`. `Config { server: Server }` and
  `Server { address: IpAddr, port: NonZeroU16 }`, both with
  `#[serde(default, deny_unknown_fields)]` and a hand-written `Default`.
- **Rationale**:
  - `default` on each struct makes missing keys and tables fall back
    (FR-006), and an empty file is valid.
  - `deny_unknown_fields` rejects typos (FR-007).
  - `IpAddr` rejects bad addresses, and `NonZeroU16` rejects `0` and
    anything above 65535 (FR-005), so there is no custom validation
    code.
  - `toml`'s error `Display` already includes line, column and a
    snippet; we prefix it with the file path.
- **Alternatives considered**: manual validation after parsing into
  strings or `i64` (more code); `figment` or `config` crates for layering
  (heavy for two options; the merge is two lines).

## 3. Default file

- **Decision**: the commented TOML written when the file is missing lives
  in its own file, `crates/oxide-config/src/default.toml`, and is
  embedded at compile time with
  `const DEFAULT_FILE: &str = include_str!("default.toml");`. A unit test
  asserts that `parse(DEFAULT_FILE) == Config::default()`, so the two
  cannot drift.
- **Rationale**:
  - It has comments (FR-004), and `toml` serialization cannot emit them,
    so the template is hand-written text.
  - As a real `.toml` file, editors highlight, format and validate it.
    The template will grow with every new option without cluttering
    `lib.rs`, and its diffs stay separate from code changes.
  - `include_str!` embeds it in the binary, so there is no runtime file
    access. The test keeps it honest.
- **Alternatives considered**: a `r#"…"#` string literal inside `lib.rs`
  (used at first, and by the earlier oxide implementation; fine while
  small, but it hides the TOML from tooling and grows inside the code).

## 4. Load-or-create

- **Decision**: `pub fn load(folder: &Path) -> io::Result<Config>`:
  1. `fs::create_dir_all(folder)`; on error, return
     `server folder <path>: <err>`. This covers a missing folder (it gets
     created) and a path that is a file (FR-002).
  2. Read `folder/config.toml`. On `NotFound`, write `DEFAULT_FILE`,
     print `created <path>` and use it (FR-004). Other read or write
     errors become `<path>: <err>`.
  3. Parse. A parse error becomes an `InvalidData` error with the message
     `<path>: <toml error>` (FR-007).
- **Rationale**: one function and one error type (`io::Error` with a
  message), which matches the rest of the code and needs no error crate.
- **Alternatives considered**: a custom error enum or `anyhow`
  (unnecessary for messages that are only printed).

## 5. Precedence

- **Decision**: in `main`, after `load`:
  `if let Some(a) = cli.address { config.server.address = a }`, and the
  same for `port`.
- **Rationale**: this is the whole merge (FR-008, SC-002). Flags never
  touch the file, because the file is written only from `DEFAULT_FILE`
  (SC-004).

## 6. Error output and exit code

- **Decision**: `main` returns `std::process::ExitCode`. On any startup
  error it prints `error: <message>` once to stderr and returns
  `ExitCode::FAILURE`. The bind error keeps the message
  `failed to bind <addr>: <err>` (FR-010 edge case). clap's own errors
  exit with code 2, and `--help` exits with code 0.
- **Rationale**: today `main` returns `io::Result`, so a failed bind
  prints the message and then a second `Error: Os { … }` debug line. This
  feature adds many more user-facing errors, so it fixes that.

## 7. Working directory

- **Decision**: do not `chdir` into the server folder. Pass the folder
  path along and join file paths onto it.
- **Rationale**: this avoids hidden global state, and tests can run in
  parallel with different temp folders.

## 8. Address type

- **Decision**: `server.address` is an IP address only (IPv4 or IPv6),
  not a hostname.
- **Rationale**: this matches the spec ("IP address to listen on") and
  the earlier implementation. A hostname would need DNS resolution at
  bind time, which no requirement asks for.
