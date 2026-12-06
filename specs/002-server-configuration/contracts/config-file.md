# Contract: `config.toml`

Location: `<server folder>/config.toml`. Format: TOML.

## Default contents

Written when the file is missing. The source of truth is
`crates/oxide-config/src/default.toml`, which is embedded in the binary.
Parsing it MUST give the defaults (a unit test checks this).

```toml
# oxide server configuration.

[server]
# IP address to listen on. 127.0.0.1 accepts only local connections; 0.0.0.0 accepts them on every interface.
address = "127.0.0.1"

# TCP port to listen on (1-65535).
port = 25565
```

## Options

See [data-model.md](../data-model.md#config-file-configtoml-crate-oxide-config)
for types, defaults and validation.

## Valid examples

```toml
# empty file: all defaults
```

```toml
[server]
port = 25570          # address stays 127.0.0.1
```

## Invalid examples (startup stops, exit 1)

| File content | Why |
|--------------|-----|
| `[server]` + `port = 0` | port out of range |
| `[server]` + `port = 70000` | port out of range |
| `[server]` + `address = "abc"` | not an IP address |
| `[server]` + `prot = 25565` | unknown key |
| `[srever]` | unknown table |
| `[server` | TOML syntax error |

The error message starts with the file path, followed by the parser's
message, which includes the line and column.

## Library API (`oxide-config`)

| Item | Purpose |
|------|---------|
| `Config { server: Server }` | Whole file; `Default` gives the defaults |
| `Server { address: IpAddr, port: NonZeroU16 }` | `[server]` table |
| `FILE_NAME: &str = "config.toml"` | File name inside the folder |
| `load(folder: &Path) -> io::Result<Config>` | Create folder/file if missing, read, parse |
