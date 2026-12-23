use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    server: Server,
    database: Database,
    #[serde(default)]
    warehouses: Vec<Warehouse>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Server {
    host: String,
    port: u16,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Database {
    url_env: String,
    #[serde(default = "default_max_connections")]
    max_connections: u32,
}

fn default_max_connections() -> u32 {
    10
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Warehouse {
    code: String,
    city: String,
    #[serde(default)]
    capacity: Option<u32>,
}

impl Config {
    fn validate(&self) -> Result<(), String> {
        if self.server.port == 0 {
            return Err("server.port must not be 0".into());
        }
        if !(1..=500).contains(&self.database.max_connections) {
            return Err("database.max_connections must be 1-500".into());
        }
        let mut codes = std::collections::HashSet::new();
        for w in &self.warehouses {
            if !codes.insert(&w.code) {
                return Err(format!("duplicate warehouse code {}", w.code));
            }
        }
        Ok(())
    }
}

fn load(path: &str) -> Result<Config, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let cfg: Config =
        toml::from_str(&text).map_err(|e| format!("{path}: {e}"))?;
    cfg.validate()?;
    Ok(cfg)
}

fn main() {
    match load("config.toml") {
        Ok(cfg) => {
            println!("server {}:{}", cfg.server.host, cfg.server.port);
            println!(
                "db url from ${} (pool {})",
                cfg.database.url_env, cfg.database.max_connections
            );
            for w in &cfg.warehouses {
                println!(
                    "warehouse {} in {} capacity {:?}",
                    w.code, w.city, w.capacity
                );
            }
        }
        Err(e) => {
            eprintln!("config error: {e}");
            std::process::exit(1);
        }
    }
}
