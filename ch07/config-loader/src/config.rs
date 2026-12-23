use std::collections::HashSet;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

#[derive(Debug, Clone, PartialEq)]
pub struct Config {
    pub host: String,
    pub port: u16,
    pub max_connections: u32,
    pub log_level: LogLevel,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("cannot read config file {path}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("line {line}: expected `key = value`")]
    Syntax { line: usize },
    #[error("line {line}: unknown key `{key}`")]
    UnknownKey { line: usize, key: String },
    #[error("line {line}: key `{key}` appears more than once")]
    DuplicateKey { line: usize, key: String },
    #[error("line {line}: invalid value `{value}` for `{key}`: {reason}")]
    InvalidValue {
        line: usize,
        key: String,
        value: String,
        reason: String,
    },
    #[error("missing required key `{0}`")]
    Missing(&'static str),
}

impl Config {
    pub fn load(path: impl AsRef<Path>) -> Result<Config, ConfigError> {
        let path = path.as_ref();
        let io_err = |source| ConfigError::Io {
            path: path.display().to_string(),
            source,
        };
        let file = File::open(path).map_err(io_err)?;
        Self::parse(BufReader::new(file)).map_err(|e| match e {
            // Attach the real path to I/O errors raised while reading.
            ConfigError::Io { source, .. } => io_err(source),
            other => other,
        })
    }

    /// Parses from any buffered reader, which makes testing easy.
    pub fn parse(reader: impl BufRead) -> Result<Config, ConfigError> {
        let mut host = None;
        let mut port = None;
        let mut max_connections = 20;
        let mut log_level = LogLevel::Info;
        let mut seen = HashSet::new();

        for (index, line) in reader.lines().enumerate() {
            let line_no = index + 1;
            let line = line.map_err(|source| ConfigError::Io {
                path: String::from("<reader>"),
                source,
            })?;
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            let (key, value) = line
                .split_once('=')
                .map(|(k, v)| (k.trim(), v.trim()))
                .ok_or(ConfigError::Syntax { line: line_no })?;

            if !seen.insert(key.to_string()) {
                return Err(ConfigError::DuplicateKey {
                    line: line_no,
                    key: key.into(),
                });
            }

            let invalid = |reason: &str| ConfigError::InvalidValue {
                line: line_no,
                key: key.to_string(),
                value: value.to_string(),
                reason: reason.to_string(),
            };

            match key {
                "host" if value.is_empty() => {
                    return Err(invalid("must not be empty"));
                }
                "host" => host = Some(value.to_string()),
                "port" => {
                    let p: u16 = value
                        .parse()
                        .map_err(|_| invalid("must be 1-65535"))?;
                    if p == 0 {
                        return Err(invalid("must be 1-65535"));
                    }
                    port = Some(p);
                }
                "max_connections" => {
                    max_connections = value
                        .parse()
                        .ok()
                        .filter(|n| (1..=10_000).contains(n))
                        .ok_or_else(|| invalid("must be 1-10000"))?;
                }
                "log_level" => {
                    log_level = match value {
                        "error" => LogLevel::Error,
                        "warn" => LogLevel::Warn,
                        "info" => LogLevel::Info,
                        "debug" => LogLevel::Debug,
                        "trace" => LogLevel::Trace,
                        _ => {
                            return Err(invalid(
                                "use error|warn|info|debug|trace",
                            ));
                        }
                    };
                }
                _ => {
                    return Err(ConfigError::UnknownKey {
                        line: line_no,
                        key: key.into(),
                    });
                }
            }
        }

        Ok(Config {
            host: host.ok_or(ConfigError::Missing("host"))?,
            port: port.ok_or(ConfigError::Missing("port"))?,
            max_connections,
            log_level,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Config, ConfigError> {
        Config::parse(text.as_bytes())
    }

    #[test]
    fn valid_config_with_defaults() {
        let cfg = parse("host = localhost\nport = 9000\n").unwrap();
        assert_eq!(cfg.port, 9000);
        assert_eq!(cfg.max_connections, 20);
        assert_eq!(cfg.log_level, LogLevel::Info);
    }

    #[test]
    fn reports_line_of_bad_port() {
        let err = parse("host = a\n# comment\nport = 70000\n").unwrap_err();
        assert!(matches!(err, ConfigError::InvalidValue { line: 3, .. }));
        assert_eq!(
            err.to_string(),
            "line 3: invalid value `70000` for `port`: must be 1-65535"
        );
    }

    #[test]
    fn catches_typos_duplicates_and_missing_keys() {
        assert!(matches!(
            parse("prot = 1"),
            Err(ConfigError::UnknownKey { .. })
        ));
        assert!(matches!(
            parse("host = a\nhost = b"),
            Err(ConfigError::DuplicateKey { line: 2, .. })
        ));
        assert!(matches!(
            parse("host = a"),
            Err(ConfigError::Missing("port"))
        ));
        assert!(matches!(
            parse("just words"),
            Err(ConfigError::Syntax { line: 1 })
        ));
    }
}
