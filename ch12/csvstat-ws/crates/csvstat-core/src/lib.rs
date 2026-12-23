//! Column statistics for simple, comma-separated data.
//!
//! This parser handles plain CSV without quoted fields. For full RFC 4180
//! support (quotes, embedded commas, newlines) use the `csv` crate.

use std::collections::HashSet;
use std::io::BufRead;

/// Summary of one column.
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnSummary {
    /// Every non-empty value parsed as a number.
    Numeric {
        count: usize,
        min: f64,
        max: f64,
        mean: f64,
    },
    /// At least one non-empty value was not a number.
    Text {
        count: usize,
        distinct: usize,
        longest: usize,
    },
}

/// A named column and its summary.
#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub summary: ColumnSummary,
}

/// Errors produced while reading input.
#[derive(Debug, thiserror::Error)]
pub enum StatError {
    #[error("input is empty (expected a header row)")]
    Empty,
    #[error("line {line}: expected {expected} fields, found {found}")]
    FieldCount {
        line: usize,
        expected: usize,
        found: usize,
    },
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Reads a header row followed by data rows, and summarizes every column.
///
/// Blank lines are skipped. Empty cells are ignored when computing statistics.
pub fn summarize(reader: impl BufRead) -> Result<Vec<Column>, StatError> {
    let mut lines = reader.lines();
    let header = lines.next().ok_or(StatError::Empty)??;
    let names: Vec<String> =
        header.split(',').map(|s| s.trim().to_string()).collect();
    let mut values: Vec<Vec<String>> = vec![Vec::new(); names.len()];

    for (index, line) in lines.enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split(',').map(str::trim).collect();
        if fields.len() != names.len() {
            return Err(StatError::FieldCount {
                line: index + 2, // +1 for 1-based numbering, +1 for the header
                expected: names.len(),
                found: fields.len(),
            });
        }
        for (column, field) in values.iter_mut().zip(fields) {
            column.push(field.to_string());
        }
    }

    Ok(names
        .into_iter()
        .zip(values)
        .map(|(name, vals)| Column {
            name,
            summary: summarize_column(&vals),
        })
        .collect())
}

fn summarize_column(values: &[String]) -> ColumnSummary {
    let present: Vec<&str> = values
        .iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .collect();
    // Some(all numbers) if every present value parses; None if any does not.
    let numbers: Option<Vec<f64>> =
        present.iter().map(|v| v.parse::<f64>().ok()).collect();

    match numbers {
        Some(nums) if !nums.is_empty() => {
            let min = nums.iter().copied().fold(f64::INFINITY, f64::min);
            let max = nums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let mean = nums.iter().sum::<f64>() / nums.len() as f64;
            ColumnSummary::Numeric {
                count: nums.len(),
                min,
                max,
                mean,
            }
        }
        _ => ColumnSummary::Text {
            count: present.len(),
            distinct: present.iter().collect::<HashSet<_>>().len(),
            longest: present
                .iter()
                .map(|v| v.chars().count())
                .max()
                .unwrap_or(0),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_and_text_columns() {
        let data = "id,city\n1,Pune\n3,Delhi\n2,Pune\n";
        let cols = summarize(data.as_bytes()).expect("valid input");
        assert_eq!(
            cols[0].summary,
            ColumnSummary::Numeric {
                count: 3,
                min: 1.0,
                max: 3.0,
                mean: 2.0
            }
        );
        assert_eq!(
            cols[1].summary,
            ColumnSummary::Text {
                count: 3,
                distinct: 2,
                longest: 5
            }
        );
    }

    #[test]
    fn reports_bad_row_with_line_number() {
        let err =
            summarize("a,b\n1,2\n3\n".as_bytes()).expect_err("row 3 is short");
        assert_eq!(err.to_string(), "line 3: expected 2 fields, found 1");
    }

    #[test]
    fn empty_input_is_an_error() {
        assert!(matches!(summarize("".as_bytes()), Err(StatError::Empty)));
    }
}
