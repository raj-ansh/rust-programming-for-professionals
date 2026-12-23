use std::env;
use std::process::ExitCode;

fn celsius_to_fahrenheit(c: f64) -> f64 {
    c * 9.0 / 5.0 + 32.0
}

fn fahrenheit_to_celsius(f: f64) -> f64 {
    (f - 32.0) * 5.0 / 9.0
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("Usage: tempconv <value> <C|F>");
        return ExitCode::from(2);
    }

    // Try to turn the text into a floating-point number.
    let value: f64 = match args[1].parse() {
        Ok(number) => number,
        Err(_) => {
            eprintln!("Error: '{}' is not a number", args[1]);
            return ExitCode::from(2);
        }
    };

    match args[2].to_uppercase().as_str() {
        "C" => {
            let f = celsius_to_fahrenheit(value);
            println!("{value:.1} °C = {f:.1} °F");
        }
        "F" => {
            let c = fahrenheit_to_celsius(value);
            println!("{value:.1} °F = {c:.1} °C");
        }
        other => {
            eprintln!("Error: unknown unit '{other}' (use C or F)");
            return ExitCode::from(2);
        }
    }

    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freezing_point_converts_both_ways() {
        assert_eq!(celsius_to_fahrenheit(0.0), 32.0);
        assert_eq!(fahrenheit_to_celsius(32.0), 0.0);
    }

    #[test]
    fn body_temperature_round_trips() {
        let c = 37.0;
        let back = fahrenheit_to_celsius(celsius_to_fahrenheit(c));
        // Floating-point arithmetic is not exact, so compare with a tolerance.
        assert!((back - c).abs() < 1e-9);
    }
}
