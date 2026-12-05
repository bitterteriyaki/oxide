//! oxide's configuration file, config.toml.

use std::fs;
use std::io::{self, ErrorKind};
use std::net::{IpAddr, Ipv4Addr};
use std::num::NonZeroU16;
use std::path::Path;
use std::str::FromStr;

use serde::Deserialize;

/// The config file's name inside the server folder.
pub const FILE_NAME: &str = "config.toml";

/// Written when no config file exists yet. Must parse to `Config::default()`.
const DEFAULT_FILE: &str = include_str!("default.toml");

/// The whole config file. Missing keys take their defaults.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub server: Server,
    pub network: Network,
    pub logging: Logging,
}

/// The `[server]` table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Server {
    pub motd: Motd,
    pub max_players: MaxPlayers,
}

/// Description shown in the server list: at most 64 UTF-16 code units, no
/// `§` (the reply's field separator) and no control characters.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Motd(String);

impl Motd {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for Motd {
    fn default() -> Self {
        Self("An oxide server".into())
    }
}

impl TryFrom<String> for Motd {
    type Error = String;

    fn try_from(s: String) -> Result<Self, Self::Error> {
        if s.encode_utf16().count() > 64 {
            return Err("motd is longer than 64 characters".into());
        }

        if s.contains('§') {
            return Err("motd must not contain '§'".into());
        }

        if s.chars().any(char::is_control) {
            return Err("motd must not contain control characters".into());
        }

        Ok(Self(s))
    }
}

impl FromStr for Motd {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::try_from(s.to_owned())
    }
}

/// Maximum player count shown in the server list: 1 to 2147483647.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u32")]
pub struct MaxPlayers(u32);

impl MaxPlayers {
    const RANGE_ERROR: &str = "max_players must be between 1 and 2147483647";

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Default for MaxPlayers {
    fn default() -> Self {
        Self(20)
    }
}

impl TryFrom<u32> for MaxPlayers {
    type Error = String;

    fn try_from(n: u32) -> Result<Self, Self::Error> {
        if n == 0 || n > i32::MAX as u32 {
            return Err(Self::RANGE_ERROR.into());
        }

        Ok(Self(n))
    }
}

impl FromStr for MaxPlayers {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let n: u32 = s.parse().map_err(|_| Self::RANGE_ERROR.to_owned())?;

        Self::try_from(n)
    }
}

/// The `[network]` table.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Network {
    pub address: IpAddr,
    pub port: NonZeroU16,
}

impl Default for Network {
    fn default() -> Self {
        Self {
            address: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: NonZeroU16::new(25565).unwrap(),
        }
    }
}

/// The `[logging]` table.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Logging {
    pub level: Level,
}

/// Minimum level of messages to print, from the file or `--log-level`.
/// Lower case only; there is no `off`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Error,
    Warn,
    #[default]
    Info,
    Debug,
    Trace,
}

impl From<Level> for tracing::level_filters::LevelFilter {
    fn from(level: Level) -> Self {
        match level {
            Level::Error => Self::ERROR,
            Level::Warn => Self::WARN,
            Level::Info => Self::INFO,
            Level::Debug => Self::DEBUG,
            Level::Trace => Self::TRACE,
        }
    }
}

fn parse(text: &str) -> Result<Config, toml::de::Error> {
    toml::from_str(text)
}

/// Reads `config.toml` from `folder`, first creating the folder (with its
/// parents) and writing the default file if they are missing.
pub fn load(folder: &Path) -> io::Result<Config> {
    fs::create_dir_all(folder).map_err(|e| {
        io::Error::new(e.kind(), format!("server folder {}: {e}", folder.display()))
    })?;

    let path = folder.join(FILE_NAME);
    let with_path = |e: io::Error| io::Error::new(e.kind(), format!("{}: {e}", path.display()));

    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            fs::write(&path, DEFAULT_FILE).map_err(with_path)?;
            tracing::info!("created {}", path.display());

            DEFAULT_FILE.to_owned()
        }
        Err(e) => return Err(with_path(e)),
    };

    parse(&text).map_err(|e| {
        let message = format!("{}: {}", path.display(), e.to_string().trim_end());
        io::Error::new(ErrorKind::InvalidData, message)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_matches_defaults() {
        assert_eq!(parse(DEFAULT_FILE).unwrap(), Config::default());
    }

    #[test]
    fn empty_file_uses_defaults() {
        assert_eq!(parse("").unwrap(), Config::default());
    }

    #[test]
    fn missing_keys_fall_back() {
        let config = parse("[network]\nport = 25570").unwrap();

        assert_eq!(config.network.port.get(), 25570);
        assert_eq!(config.network.address, Network::default().address);
    }

    #[test]
    fn invalid_files_are_rejected() {
        let cases = [
            "[network]\nport = 0",
            "[network]\nport = 70000",
            "[network]\naddress = \"abc\"",
            "[network]\nprot = 25565",
            "[srever]",
            "[server",
            "[server]\nmotd = \"a§b\"",
            "[server]\nmotd = \"x\\ny\"",
            "[server]\nmax_players = 0",
            "[server]\nmax_players = -5",
            "[server]\nmax_players = 2147483648",
            "[server]\nmax_players = \"20\"",
            "[logging]\nlevel = \"loud\"",
            "[logging]\nlevel = \"INFO\"",
            "[logging]\nlevel = \"off\"",
            "[logging]\nlvl = \"info\"",
        ];

        for case in cases {
            assert!(parse(case).is_err(), "accepted: {case:?}");
        }
    }

    #[test]
    fn old_server_keys_are_rejected() {
        for case in ["[server]\naddress = \"0.0.0.0\"", "[server]\nport = 25565"] {
            let err = parse(case).unwrap_err();

            assert!(err.to_string().contains("unknown field"), "{err}");
        }
    }

    #[test]
    fn valid_motds_are_accepted() {
        let long = "x".repeat(64);

        for motd in ["", "Survival — season 2", long.as_str()] {
            assert!(motd.parse::<Motd>().is_ok(), "rejected: {motd:?}");
        }
    }

    #[test]
    fn invalid_motds_are_rejected() {
        let too_long = "x".repeat(65);
        let wide = "😀".repeat(33); // 66 UTF-16 code units

        for motd in [
            "a§b",
            "line\nbreak",
            "tab\there",
            too_long.as_str(),
            wide.as_str(),
        ] {
            assert!(motd.parse::<Motd>().is_err(), "accepted: {motd:?}");
        }
    }

    #[test]
    fn max_players_range_is_enforced() {
        for ok in ["1", "20", "2147483647"] {
            assert!(ok.parse::<MaxPlayers>().is_ok(), "rejected: {ok}");
        }

        for bad in ["0", "2147483648", "-5", "abc"] {
            assert!(bad.parse::<MaxPlayers>().is_err(), "accepted: {bad}");
        }
    }

    /// The 1.0 client is assumed to accept at most 100 characters of
    /// `<motd>§<online>§<max>` (research.md §1 of feature 004); the longest
    /// MOTD with the largest player limit must fit.
    #[test]
    fn worst_case_status_fits_client_limit() {
        let status = format!("{}§0§{}", "x".repeat(64), i32::MAX);

        assert!(status.encode_utf16().count() <= 100, "{status}");
    }

    #[test]
    fn motd_is_parsed() {
        let config = parse("[server]\nmotd = \"Hi\"").unwrap();

        assert_eq!(config.server.motd.as_str(), "Hi");
    }

    #[test]
    fn level_is_parsed() {
        let config = parse("[logging]\nlevel = \"debug\"").unwrap();

        assert_eq!(config.logging.level, Level::Debug);
    }

    #[test]
    fn level_defaults_to_info_without_table() {
        let config = parse("[network]\nport = 25570").unwrap();

        assert_eq!(config.logging.level, Level::Info);
    }

    #[test]
    fn load_creates_default_file() {
        let dir = tempfile::tempdir().unwrap();
        let config = load(dir.path()).unwrap();
        let written = fs::read_to_string(dir.path().join(FILE_NAME)).unwrap();

        assert_eq!(config, Config::default());
        assert_eq!(written, DEFAULT_FILE);
    }

    #[test]
    fn load_reads_existing_file_without_changing_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        let text = "[network]\nport = 25570";
        fs::write(&path, text).unwrap();

        let config = load(dir.path()).unwrap();

        assert_eq!(config.network.port.get(), 25570);
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }

    #[test]
    fn load_error_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE_NAME);
        fs::write(&path, "[network]\nport = 0").unwrap();

        let err = load(dir.path()).unwrap_err();

        assert!(
            err.to_string().starts_with(&path.display().to_string()),
            "{err}"
        );
    }

    #[test]
    fn load_creates_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("a/b/c");

        assert_eq!(load(&folder).unwrap(), Config::default());
        assert!(folder.join(FILE_NAME).is_file());
    }

    #[test]
    fn load_rejects_a_file_as_folder() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        fs::write(&file, "").unwrap();

        let err = load(&file).unwrap_err();

        assert!(err.to_string().starts_with("server folder"), "{err}");
    }
}
