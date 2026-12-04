# Oxide

A Minecraft server written in Rust.

Oxide currently speaks the **Minecraft 1.0** protocol (protocol version 22). The plan is to implement 1.0 completely, then move up through later versions one at a time.

## Status

Working today:

- Server list ping with a live player count
- Offline-mode login (no Mojang authentication)
- A flat stone world of 7×7 chunks around spawn
- Breaking and placing blocks, kept in memory while the server runs
- Multiplayer: players see each other move, chat, the Tab list, join and leave messages, and block changes from everyone

Not there yet: survival mechanics, inventories, saving the world, terrain generation, mobs, redstone and most other gameplay.

### Known issues

- The client spawns one block too low, with its legs inside the floor. Jumping once fixes it.

## Running

Requires Rust 1.100 or later. With [mise](https://mise.jdx.dev), `mise install` sets up the toolchain from `mise.toml`.

```sh
cargo run --release
```

Then connect with a Minecraft **1.0** client (create a 1.0 installation in the launcher) to `localhost`.

## Configuration

On first start Oxide writes a `config.toml` in the directory it runs from:

```toml
# IP address to listen on. 0.0.0.0 accepts connections on every interface.
address = "0.0.0.0"

# TCP port to listen on.
port = 25565
```

Missing keys fall back to these defaults. Unknown keys and invalid values stop the server with an error pointing at the line.

## Development

```sh
cargo test
cargo clippy --all-targets
```

The protocol reference used is the 1.0 revision of the [wiki.vg](https://wiki.vg) protocol documentation, now archived on the [Minecraft Wiki](https://minecraft.wiki).

## License

[MIT](LICENSE)
