use std::fs::File;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};
use csvstat_core::{Column, ColumnSummary, summarize};

/// Summarize the columns of a CSV file
#[derive(Parser, Debug)]
#[command(version, about)]
struct Args {
    /// CSV file to read, or "-" for standard input
    path: PathBuf,

    /// Only show these columns (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    columns: Vec<String>,

    /// Output format
    #[arg(long, value_enum, default_value_t = Format::Table)]
    format: Format,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum Format {
    Table,
    Csv,
}

fn main() -> ExitCode {
    let args = Args::parse();

    let result = if args.path.as_os_str() == "-" {
        summarize(io::stdin().lock())
    } else {
        match File::open(&args.path) {
            Ok(file) => summarize(BufReader::new(file)),
            Err(e) => {
                eprintln!("csvstat: {}: {e}", args.path.display());
                return ExitCode::FAILURE;
            }
        }
    };

    let columns = match result {
        Ok(columns) => columns,
        Err(e) => {
            eprintln!("csvstat: {e}");
            return ExitCode::FAILURE;
        }
    };

    let selected: Vec<&Column> = columns
        .iter()
        .filter(|c| args.columns.is_empty() || args.columns.contains(&c.name))
        .collect();

    match args.format {
        Format::Table => print_table(&selected),
        Format::Csv => print_csv(&selected),
    }
    ExitCode::SUCCESS
}

fn print_table(columns: &[&Column]) {
    for c in columns {
        match &c.summary {
            ColumnSummary::Numeric {
                count,
                min,
                max,
                mean,
            } => println!(
                "{:<10} numeric count={count} min={min:.2} max={max:.2} mean={mean:.2}",
                c.name
            ),
            ColumnSummary::Text {
                count,
                distinct,
                longest,
            } => println!(
                "{:<10} text    count={count} distinct={distinct} longest={longest}",
                c.name
            ),
        }
    }
}

fn print_csv(columns: &[&Column]) {
    println!("column,kind,count,min,max,mean,distinct");
    for c in columns {
        match &c.summary {
            ColumnSummary::Numeric {
                count,
                min,
                max,
                mean,
            } => {
                println!("{},numeric,{count},{min},{max},{mean},", c.name)
            }
            ColumnSummary::Text {
                count, distinct, ..
            } => {
                println!("{},text,{count},,,,{distinct}", c.name)
            }
        }
    }
}
