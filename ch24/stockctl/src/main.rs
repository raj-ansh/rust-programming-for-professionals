//! stockctl: manage Acme's stock levels from the terminal.

use anyhow::{Context, bail};
use clap::{Parser, Subcommand};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Exit code for "the command worked and found low stock".
const EXIT_LOW_STOCK: u8 = 3;

#[derive(Parser)]
#[command(name = "stockctl", version, about = "Manage stock levels")]
struct Cli {
    /// Inventory file
    #[arg(
        long,
        global = true,
        env = "STOCKCTL_FILE",
        default_value = "stock.json"
    )]
    file: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Add a new item
    Add {
        #[arg(value_parser = parse_sku)]
        sku: String,
        /// Display name
        #[arg(long)]
        name: String,
        /// Initial quantity
        #[arg(long, default_value_t = 0)]
        qty: u32,
        /// Quantity at or below which the item counts as low
        #[arg(long, default_value_t = 5)]
        reorder_at: u32,
    },
    /// Change the quantity by DELTA (negative to take stock out)
    Adjust {
        #[arg(value_parser = parse_sku)]
        sku: String,
        #[arg(allow_negative_numbers = true)]
        delta: i64,
    },
    /// List items
    List {
        /// Only items at or below their reorder level
        #[arg(long)]
        low: bool,
        /// Print JSON instead of a table
        #[arg(long)]
        json: bool,
    },
    /// Remove an item
    Remove {
        #[arg(value_parser = parse_sku)]
        sku: String,
    },
    /// Exit with status 3 if any item is at or below its reorder level
    Check,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Item {
    name: String,
    qty: u32,
    reorder_at: u32,
}

impl Item {
    fn is_low(&self) -> bool {
        self.qty <= self.reorder_at
    }
}

/// SKU -> item, kept sorted so output and files are stable.
#[derive(Default, Serialize, Deserialize)]
struct Inventory {
    items: BTreeMap<String, Item>,
}

/// clap value parser: rejects malformed SKUs as usage errors (exit 2).
fn parse_sku(s: &str) -> Result<String, String> {
    let valid = !s.is_empty()
        && s.len() <= 12
        && s.contains('-')
        && s.chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-');
    if valid {
        Ok(s.to_string())
    } else {
        Err("expected a SKU like ABC-123 (uppercase, digits, dashes)".into())
    }
}

fn load(path: &Path) -> anyhow::Result<Inventory> {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).with_context(|| {
            format!("{} is not a valid inventory", path.display())
        }),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Inventory::default()),
        Err(e) => {
            Err(e).with_context(|| format!("cannot read {}", path.display()))
        }
    }
}

/// Writes to a temporary file, then renames it over the original. A rename
/// within one directory is atomic on mainstream file systems, so readers see
/// either the old file or the new one, never a half-written file.
fn save(path: &Path, inventory: &Inventory) -> anyhow::Result<()> {
    let json = serde_json::to_string_pretty(inventory)? + "\n";
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, json)
        .with_context(|| format!("cannot write {}", tmp.display()))?;
    fs::rename(&tmp, path)
        .with_context(|| format!("cannot replace {}", path.display()))?;
    Ok(())
}

fn print_table<'a>(items: impl Iterator<Item = (&'a String, &'a Item)>) {
    println!("{:<12} {:>6} {:>8}  NAME", "SKU", "QTY", "REORDER");
    for (sku, item) in items {
        let flag = if item.is_low() { "  (low)" } else { "" };
        println!(
            "{:<12} {:>6} {:>8}  {}{flag}",
            sku, item.qty, item.reorder_at, item.name
        );
    }
}

fn run(cli: Cli) -> anyhow::Result<ExitCode> {
    let mut inventory = load(&cli.file)?;

    match cli.command {
        Command::Add {
            sku,
            name,
            qty,
            reorder_at,
        } => {
            if inventory.items.contains_key(&sku) {
                bail!("{sku} already exists (use `adjust` to change stock)");
            }
            inventory.items.insert(
                sku.clone(),
                Item {
                    name,
                    qty,
                    reorder_at,
                },
            );
            save(&cli.file, &inventory)?;
            eprintln!("added {sku}");
        }
        Command::Adjust { sku, delta } => {
            let item = inventory
                .items
                .get_mut(&sku)
                .with_context(|| format!("unknown SKU {sku}"))?;
            let new_qty = i64::from(item.qty) + delta;
            let Ok(new_qty) = u32::try_from(new_qty) else {
                bail!("{sku} has {} in stock; cannot apply {delta}", item.qty);
            };
            item.qty = new_qty;
            save(&cli.file, &inventory)?;
            eprintln!("{sku}: now {new_qty}");
        }
        Command::List { low, json } => {
            let selected: BTreeMap<&String, &Item> = inventory
                .items
                .iter()
                .filter(|(_, item)| !low || item.is_low())
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&selected)?);
            } else {
                print_table(selected.into_iter());
            }
        }
        Command::Remove { sku } => {
            if inventory.items.remove(&sku).is_none() {
                bail!("unknown SKU {sku}");
            }
            save(&cli.file, &inventory)?;
            eprintln!("removed {sku}");
        }
        Command::Check => {
            let low: Vec<&String> = inventory
                .items
                .iter()
                .filter(|(_, item)| item.is_low())
                .map(|(sku, _)| sku)
                .collect();
            if !low.is_empty() {
                for sku in &low {
                    println!("{sku}");
                }
                return Ok(ExitCode::from(EXIT_LOW_STOCK));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    let cli = Cli::parse(); // exits with code 2 on usage errors
    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
