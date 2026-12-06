# Data Model: Server Configuration

## Config (file `config.toml`, crate `oxide-config`)

| Key | Type | Default | Validation |
|-----|------|---------|------------|
| `server.address` | IP address (IPv4 or IPv6) | `127.0.0.1` | Must parse as an IP address; hostnames are rejected. |
| `server.port` | integer | `25565` | 1–65535 (`0` and larger values are rejected). |

Rules:

- Every key and the `[server]` table are optional. Missing keys use the
  defaults, and an empty file is valid.
- Unknown keys or tables anywhere are an error.
- The file is written only when it is missing, and only with the default
  contents (see [contracts/config-file.md](contracts/config-file.md)).

## Cli (crate `oxide`, `main.rs`)

| Argument | Type | Default | Notes |
|----------|------|---------|-------|
| `[FOLDER]` (positional) | path | `.` | Created with parents if missing. |
| `--address <IP>` | IP address | none | Overrides `server.address` for this run. |
| `--port <PORT>` | 1–65535 | none | Overrides `server.port` for this run. |

## Effective settings

```text
address = --address  ?? config.server.address  ?? 127.0.0.1
port    = --port     ?? config.server.port     ?? 25565
```

Computed once at startup, it gives the bind address shown in
`listening on <address>:<port>`.

## Startup sequence

```text
parse args ──err──► usage, exit 2
    │
create_dir_all(folder) ──err──► "error: server folder <path>: …", exit 1
    │
read folder/config.toml
    ├─ missing ─► write DEFAULT_FILE, print "created <path>"
    └─ other err ─► "error: <path>: …", exit 1
    │
parse ──err──► "error: <path>: <toml error with line/col>", exit 1
    │
apply flags ─► bind ──err──► "error: failed to bind <addr>: …", exit 1
    │
"listening on <addr>" ─► serve
```
