use std::collections::HashMap;
use std::env;
use std::fs;
use std::process::ExitCode;

#[derive(Debug, PartialEq)]
struct LogEntry {
    method: String,
    path: String,
    status: u16,
    duration_ms: u64,
}

/// Parses one log line. Returns None if the line is malformed.
fn parse_line(line: &str) -> Option<LogEntry> {
    let mut fields = line.split_whitespace();
    let _timestamp = fields.next()?;
    let method = fields.next()?;
    let path = fields.next()?;
    let status = fields.next()?.parse::<u16>().ok()?;
    let duration_ms = fields.next()?.parse::<u64>().ok()?;

    // Reject lines with unexpected extra fields.
    if fields.next().is_some() {
        return None;
    }

    Some(LogEntry {
        method: method.to_string(),
        path: path.to_string(),
        status,
        duration_ms,
    })
}

struct Summary {
    total: usize,
    malformed: usize,
    client_errors: usize,
    server_errors: usize,
    total_duration_ms: u64,
    slowest: Option<LogEntry>,
    hits_by_path: HashMap<String, usize>,
}

fn summarize(text: &str) -> Summary {
    let mut summary = Summary {
        total: 0,
        malformed: 0,
        client_errors: 0,
        server_errors: 0,
        total_duration_ms: 0,
        slowest: None,
        hits_by_path: HashMap::new(),
    };

    for line in text.lines() {
        if line.trim().is_empty() {
            continue;
        }
        let Some(entry) = parse_line(line) else {
            summary.malformed += 1;
            continue;
        };

        summary.total += 1;
        summary.total_duration_ms += entry.duration_ms;
        match entry.status {
            400..=499 => summary.client_errors += 1,
            500..=599 => summary.server_errors += 1,
            _ => {}
        }
        *summary.hits_by_path.entry(entry.path.clone()).or_insert(0) += 1;

        let is_slowest = match &summary.slowest {
            Some(current) => entry.duration_ms > current.duration_ms,
            None => true,
        };
        if is_slowest {
            summary.slowest = Some(entry);
        }
    }
    summary
}

fn top_paths(hits: &HashMap<String, usize>, n: usize) -> Vec<(&str, usize)> {
    let mut pairs: Vec<(&str, usize)> = hits
        .iter()
        .map(|(path, count)| (path.as_str(), *count))
        .collect();
    // Highest count first; ties broken alphabetically for stable output.
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    pairs.truncate(n);
    pairs
}

fn print_report(s: &Summary) {
    println!("Requests:       {}", s.total);
    println!("Malformed:      {}", s.malformed);
    if s.total == 0 {
        return;
    }
    let pct = s.server_errors as f64 * 100.0 / s.total as f64;
    println!("Server errors:  {} ({pct:.1}%)", s.server_errors);
    println!("Client errors:  {}", s.client_errors);
    println!(
        "Avg duration:   {} ms",
        s.total_duration_ms / s.total as u64
    );
    if let Some(slow) = &s.slowest {
        println!(
            "Slowest:        {} {} -> {} in {} ms",
            slow.method, slow.path, slow.status, slow.duration_ms
        );
    }
    println!("Top paths:");
    for (path, count) in top_paths(&s.hits_by_path, 3) {
        println!("  {count:>4}  {path}");
    }
}

fn main() -> ExitCode {
    let Some(file_name) = env::args().nth(1) else {
        eprintln!("Usage: logsum <access-log-file>");
        return ExitCode::from(2);
    };

    let text = match fs::read_to_string(&file_name) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("Error: cannot read '{file_name}': {err}");
            return ExitCode::FAILURE;
        }
    };

    let summary = summarize(&text);
    print_report(&summary);
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_valid_line() {
        let entry =
            parse_line("2026-12-01T10:15:02Z GET /api/orders 200 35").unwrap();
        assert_eq!(entry.method, "GET");
        assert_eq!(entry.status, 200);
        assert_eq!(entry.duration_ms, 35);
    }

    #[test]
    fn rejects_bad_lines() {
        assert_eq!(parse_line("garbage"), None);
        assert_eq!(parse_line("t GET /x notanumber 5"), None);
        assert_eq!(parse_line("t GET /x 200 5 extra"), None);
    }

    #[test]
    fn counts_errors_and_paths() {
        let log = "t GET /a 200 1\nt GET /a 500 9\nt GET /b 404 2\nbad\n";
        let s = summarize(log);
        assert_eq!(s.total, 3);
        assert_eq!(s.malformed, 1);
        assert_eq!(s.server_errors, 1);
        assert_eq!(s.client_errors, 1);
        assert_eq!(top_paths(&s.hits_by_path, 1), vec![("/a", 2)]);
        assert_eq!(s.slowest.unwrap().duration_ms, 9);
    }
}
