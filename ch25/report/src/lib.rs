//! Order report: unique customers and quantity per SKU.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

/// Generates `n` deterministic sample lines with 5,000 distinct customers,
/// whose emails appear in two different letter cases.
pub fn sample(n: usize) -> Vec<String> {
    const SKUS: [&str; 4] = ["MUG-1", "LMP-001", "PEN-9", "DSK-7"];
    (0..n)
        .map(|i| {
            let customer = i % 5_000;
            let email = if i % 2 == 0 {
                format!("Customer{customer}@Example.com")
            } else {
                format!("customer{customer}@example.com")
            };
            format!("{i},{email},{},{}", SKUS[i % 4], i % 3 + 1)
        })
        .collect()
}

/// The original implementation: correct, but slow.
pub fn report_slow(lines: &[String]) -> String {
    let mut customers: Vec<String> = Vec::new();
    let mut totals: Vec<(String, u64)> = Vec::new();

    for line in lines {
        let fields: Vec<String> =
            line.split(',').map(|f| f.to_string()).collect();
        if fields.len() < 4 {
            continue;
        }
        let Ok(qty) = fields[3].parse::<u64>() else {
            continue;
        };
        let email = fields[1].to_lowercase();
        if !customers.contains(&email) {
            customers.push(email);
        }
        match totals.iter_mut().find(|(sku, _)| *sku == fields[2]) {
            Some((_, total)) => *total += qty,
            None => totals.push((fields[2].clone(), qty)),
        }
    }

    totals.sort();
    let mut out = String::new();
    out = out + &format!("unique customers: {}\n", customers.len());
    for (sku, total) in totals {
        out = out + &format!("{sku}: {total}\n");
    }
    out
}

/// The optimized implementation: same output.
pub fn report_fast(lines: &[String]) -> String {
    let mut customers: HashSet<String> = HashSet::new();
    let mut totals: BTreeMap<&str, u64> = BTreeMap::new();
    let mut lowered = String::new(); // reused buffer: no allocation per line

    for line in lines {
        let mut fields = line.split(',');
        let (Some(_id), Some(email), Some(sku), Some(qty)) =
            (fields.next(), fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let Ok(qty) = qty.parse::<u64>() else {
            continue;
        };

        if email.is_ascii() {
            lowered.clear();
            lowered.push_str(email);
            lowered.make_ascii_lowercase(); // fast path: works on bytes
        } else {
            lowered = email.to_lowercase();
        }
        if !customers.contains(lowered.as_str()) {
            customers.insert(lowered.clone()); // allocate only for new customers
        }
        *totals.entry(sku).or_insert(0) += qty;
    }

    let mut out = String::with_capacity(64 + totals.len() * 24);
    writeln!(out, "unique customers: {}", customers.len())
        .expect("String write");
    for (sku, total) in totals {
        writeln!(out, "{sku}: {total}").expect("String write");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_sample_has_known_totals() {
        let expected = "unique customers: 12\n\
                        DSK-7: 6\nLMP-001: 6\nMUG-1: 6\nPEN-9: 6\n";
        assert_eq!(report_fast(&sample(12)), expected);
    }

    #[test]
    fn fast_matches_slow() {
        for n in [0, 1, 7, 4_999, 5_001, 10_000] {
            let lines = sample(n);
            assert_eq!(report_fast(&lines), report_slow(&lines), "n = {n}");
        }
    }

    #[test]
    fn malformed_lines_are_skipped_identically() {
        let lines: Vec<String> =
            ["1,a@x.com,MUG-1,2", "broken", "2,b@x.com,MUG-1,x"]
                .map(String::from)
                .to_vec();
        assert_eq!(report_fast(&lines), report_slow(&lines));
        assert_eq!(report_fast(&lines), "unique customers: 1\nMUG-1: 2\n");
    }
}
