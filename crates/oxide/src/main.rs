use std::io::{self, IsTerminal};
use std::net::{IpAddr, SocketAddr};
use std::num::NonZeroU16;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use oxide_config::Level;
use tokio::net::TcpListener;
use tracing::level_filters::LevelFilter;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{Registry, reload};

/// Changes the log level after startup.
type LevelHandle = reload::Handle<LevelFilter, Registry>;

/// A Minecraft 1.0 server.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// Server folder; holds config.toml. Created if missing.
    #[arg(default_value = ".")]
    folder: PathBuf,

    /// IP address to listen on (overrides network.address).
    #[arg(long)]
    address: Option<IpAddr>,

    /// TCP port to listen on (overrides network.port).
    #[arg(long)]
    port: Option<NonZeroU16>,

    /// Description shown in the server list (overrides server.motd).
    #[arg(long)]
    motd: Option<oxide_config::Motd>,

    /// Maximum player count shown in the server list (overrides
    /// server.max_players).
    #[arg(long)]
    max_players: Option<oxide_config::MaxPlayers>,

    /// Minimum level of messages to print (overrides logging.level).
    #[arg(long, value_enum)]
    log_level: Option<Level>,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let level = init_logging(cli.log_level.unwrap_or_default().into());

    match run(cli, level).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Sends every event to stdout as `<UTC timestamp> <LEVEL> <message>`,
/// starting at `level`. The returned handle changes the level later, once
/// the config is loaded. Colours are used only on a terminal, unless
/// `NO_COLOR` is set (https://no-color.org).
fn init_logging(level: LevelFilter) -> LevelHandle {
    let no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let colors = io::stdout().is_terminal() && !no_color;

    let (filter, handle) = reload::Layer::new(level);
    let output = tracing_subscriber::fmt::layer()
        .with_writer(io::stdout)
        .with_target(false)
        .with_ansi(colors);

    tracing_subscriber::registry()
        .with(filter)
        .with(output)
        .init();

    handle
}

async fn run(cli: Cli, level: LevelHandle) -> io::Result<()> {
    let mut config = oxide_config::load(&cli.folder)?;
    let final_level: LevelFilter = cli.log_level.unwrap_or(config.logging.level).into();
    level.reload(final_level).map_err(io::Error::other)?;

    if let Some(address) = cli.address {
        config.network.address = address;
    }

    if let Some(port) = cli.port {
        config.network.port = port;
    }

    if let Some(motd) = cli.motd {
        config.server.motd = motd;
    }

    if let Some(max_players) = cli.max_players {
        config.server.max_players = max_players;
    }

    let addr = SocketAddr::new(config.network.address, config.network.port.get());

    let listener = TcpListener::bind(addr)
        .await
        .map_err(|e| io::Error::new(e.kind(), format!("failed to bind {addr}: {e}")))?;

    tracing::info!("listening on {addr}");

    let server = &config.server;
    oxide::serve(listener, server.motd.as_str(), server.max_players.get()).await;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("oxide").chain(args.iter().copied()))
    }

    #[test]
    fn folder_defaults_to_current() {
        assert_eq!(parse(&[]).unwrap().folder, PathBuf::from("."));
    }

    #[test]
    fn folder_is_positional() {
        let cli = parse(&["servers/creative"]).unwrap();

        assert_eq!(cli.folder, PathBuf::from("servers/creative"));
    }

    #[test]
    fn flags_are_parsed() {
        let cli = parse(&["--port", "25570", "--address", "127.0.0.1"]).unwrap();

        assert_eq!(cli.port, NonZeroU16::new(25570));
        assert_eq!(cli.address, Some(IpAddr::from([127, 0, 0, 1])));
    }

    #[test]
    fn flags_and_folder_in_any_order() {
        let cli = parse(&["--port", "25570", "dir"]).unwrap();

        assert_eq!(cli.port, NonZeroU16::new(25570));
        assert_eq!(cli.folder, PathBuf::from("dir"));
    }

    #[test]
    fn flags_default_to_none() {
        let cli = parse(&[]).unwrap();

        assert_eq!(cli.address, None);
        assert_eq!(cli.port, None);
        assert_eq!(cli.log_level, None);
    }

    #[test]
    fn motd_flag_is_parsed() {
        let cli = parse(&["--motd", "Testing"]).unwrap();

        assert_eq!(cli.motd.as_ref().map(|m| m.as_str()), Some("Testing"));
    }

    #[test]
    fn max_players_flag_is_parsed() {
        let cli = parse(&["--max-players", "100"]).unwrap();

        assert_eq!(cli.max_players.map(|m| m.get()), Some(100));
    }

    #[test]
    fn log_level_flag_is_parsed() {
        let cli = parse(&["--log-level", "debug"]).unwrap();

        assert_eq!(cli.log_level, Some(Level::Debug));
    }

    #[test]
    fn invalid_flags_are_rejected() {
        let cases: [&[&str]; 10] = [
            &["--port", "abc"],
            &["--port", "0"],
            &["--port", "70000"],
            &["--address", "abc"],
            &["--bogus"],
            &["--log-level", "loud"],
            &["--log-level", "INFO"],
            &["--motd", "a§b"],
            &["--max-players", "0"],
            &["--max-players", "abc"],
        ];

        for args in cases {
            assert!(parse(args).is_err(), "accepted: {args:?}");
        }
    }
}
