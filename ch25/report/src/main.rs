use std::time::Instant;

fn main() {
    let version = std::env::args().nth(1).unwrap_or_else(|| "fast".into());
    let lines = report::sample(200_000);

    let started = Instant::now();
    let output = match version.as_str() {
        "slow" => report::report_slow(&lines),
        _ => report::report_fast(&lines),
    };
    eprintln!("{version}: {:.1?}", started.elapsed());
    print!("{output}");
}
