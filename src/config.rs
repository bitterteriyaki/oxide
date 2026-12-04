//! Server configuration, read from a TOML file.

use std::fs;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;

use serde::Deserialize;

pub const PATH: &str = "config.toml";

/// Written when no config file exists yet. Must match `Config::default()`.
const DEFAULT_FILE: &str = r#"# Oxide server configuration.

# IP address to listen on. 0.0.0.0 accepts connections on every interface.
address = "0.0.0.0"

# TCP port to listen on.
port = 25565
"#;

#[derive(Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub address: IpAddr,
    pub port: u16,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            address: IpAddr::V4(Ipv4Addr::UNSPECIFIED),
            port: 25565,
        }
    }
}

impl Config {
    pub fn bind_addr(&self) -> SocketAddr {
        SocketAddr::new(self.address, self.port)
    }
}

fn parse(text: &str) -> io::Result<Config> {
    toml::from_str(text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Reads the config at `path`. If the file doesn't exist, writes the default
/// one there and uses it.
pub fn load(path: &Path) -> io::Result<Config> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::write(path, DEFAULT_FILE)?;
            println!("created default {}", path.display());

            DEFAULT_FILE.to_owned()
        }
        Err(e) => return Err(e),
    };

    parse(&text).map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_file_matches_default() {
        assert_eq!(parse(DEFAULT_FILE).unwrap(), Config::default());
    }

    #[test]
    fn missing_keys_use_defaults() {
        let config = parse("port = 25566").unwrap();

        assert_eq!(config.address, Config::default().address);
        assert_eq!(config.port, 25566);
    }

    #[test]
    fn ipv6_address() {
        let config = parse(r#"address = "::1""#).unwrap();

        assert_eq!(config.bind_addr().to_string(), "[::1]:25565");
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse(r#"address = "localhost""#).is_err());
        assert!(parse("port = 70000").is_err());
        assert!(parse("prot = 25565").is_err()); // typo: unknown keys are errors
    }

    #[test]
    fn load_creates_missing_file() {
        let dir = std::env::temp_dir().join(format!("oxide-config-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(PATH);
        let _ = fs::remove_file(&path);

        let config = load(&path).unwrap();
        let written = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(config, Config::default());
        assert_eq!(written, DEFAULT_FILE);
    }
}
