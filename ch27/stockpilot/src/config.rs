//! Configuration from environment variables, validated at startup.

use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

/// A secret string: its value never appears in `Debug` output or logs.
pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Secret(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(<redacted>)")
    }
}

#[derive(Debug)]
pub struct Config {
    pub addr: SocketAddr,
    pub database_path: PathBuf,
    pub api_token: Secret,
    pub json_logs: bool,
}

impl Config {
    pub fn from_env() -> Result<Config, String> {
        Config::from_lookup(|key| std::env::var(key).ok())
    }

    /// Reads settings through `get`, so tests need no real environment.
    pub fn from_lookup(
        get: impl Fn(&str) -> Option<String>,
    ) -> Result<Config, String> {
        let addr = get("STOCKPILOT_ADDR")
            .unwrap_or_else(|| "0.0.0.0:8080".to_string())
            .parse()
            .map_err(|e| format!("STOCKPILOT_ADDR is invalid: {e}"))?;
        let database_path: PathBuf = get("STOCKPILOT_DB")
            .unwrap_or_else(|| "data/stockpilot.db".to_string())
            .into();
        let token = get("STOCKPILOT_API_TOKEN")
            .ok_or("STOCKPILOT_API_TOKEN is not set")?;
        if token.chars().count() < 32 {
            return Err(
                "STOCKPILOT_API_TOKEN must be at least 32 characters".into()
            );
        }
        let json_logs = get("LOG_FORMAT").is_some_and(|v| v == "json");
        Ok(Config {
            addr,
            database_path,
            api_token: Secret::new(token),
            json_logs,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key| map.get(key).cloned()
    }

    #[test]
    fn defaults_apply_and_token_is_redacted() {
        let token = "x".repeat(32);
        let cfg =
            Config::from_lookup(lookup(&[("STOCKPILOT_API_TOKEN", &token)]))
                .expect("valid config");
        assert_eq!(cfg.addr.port(), 8080);
        assert_eq!(cfg.database_path, PathBuf::from("data/stockpilot.db"));
        assert!(!format!("{cfg:?}").contains(&token));
    }

    #[test]
    fn missing_or_short_tokens_are_rejected() {
        assert!(Config::from_lookup(lookup(&[])).is_err());
        let short =
            Config::from_lookup(lookup(&[("STOCKPILOT_API_TOKEN", "abc")]));
        assert!(short.unwrap_err().contains("at least 32"));
    }

    #[test]
    fn invalid_address_is_reported() {
        let token = "y".repeat(40);
        let err = Config::from_lookup(lookup(&[
            ("STOCKPILOT_API_TOKEN", &token),
            ("STOCKPILOT_ADDR", "not-an-address"),
        ]))
        .unwrap_err();
        assert!(err.starts_with("STOCKPILOT_ADDR is invalid"));
    }
}
