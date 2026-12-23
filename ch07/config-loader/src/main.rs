mod config;

use anyhow::{Context, Result};
use config::Config;

fn main() -> Result<()> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "app.conf".to_string());
    let cfg =
        Config::load(&path).context("failed to load service configuration")?;

    println!("listening on {}:{}", cfg.host, cfg.port);
    println!("max connections: {}", cfg.max_connections);
    println!("log level: {:?}", cfg.log_level);
    Ok(())
}
