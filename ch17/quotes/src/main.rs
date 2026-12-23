use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

#[derive(Clone)]
struct Supplier {
    name: &'static str,
    latency: Duration,
    base_cents: u64,
    /// SKUs this supplier's API returns an error for.
    fails_for: &'static [&'static str],
}

#[derive(Debug, Clone, PartialEq)]
struct Quote {
    supplier: &'static str,
    cents: u64,
}

enum Outcome {
    Quoted(Quote),
    Failed(&'static str, String),
    TimedOut(&'static str),
}

/// Stands in for an HTTP call to the supplier (see Chapter 20).
async fn request_quote(s: &Supplier, sku: &str) -> Result<Quote, String> {
    sleep(s.latency).await;
    if s.fails_for.contains(&sku) {
        return Err(format!("no data for {sku}"));
    }
    let cents = s.base_cents + 10 * sku.len() as u64;
    Ok(Quote {
        supplier: s.name,
        cents,
    })
}

/// Asks every supplier concurrently; returns the cheapest quote and problems.
async fn best_quote(
    suppliers: &[Supplier],
    sku: &str,
    in_flight: Arc<Semaphore>,
    per_supplier: Duration,
) -> (Option<Quote>, Vec<String>) {
    let mut set = JoinSet::new();
    for supplier in suppliers.iter().cloned() {
        let sku = sku.to_string();
        let in_flight = Arc::clone(&in_flight);
        set.spawn(async move {
            // Wait for a permit; it is released when `_permit` is dropped.
            let _permit = in_flight
                .acquire_owned()
                .await
                .expect("semaphore is never closed");
            match timeout(per_supplier, request_quote(&supplier, &sku)).await {
                Ok(Ok(quote)) => Outcome::Quoted(quote),
                Ok(Err(e)) => Outcome::Failed(supplier.name, e),
                Err(_elapsed) => Outcome::TimedOut(supplier.name),
            }
        });
    }

    let mut best: Option<Quote> = None;
    let mut problems = Vec::new();
    while let Some(joined) = set.join_next().await {
        match joined.expect("quote task panicked") {
            Outcome::Quoted(q) => {
                if best.as_ref().is_none_or(|b| q.cents < b.cents) {
                    best = Some(q);
                }
            }
            Outcome::Failed(name, e) => problems.push(format!("{name}: {e}")),
            Outcome::TimedOut(name) => {
                problems.push(format!("{name}: timed out"));
            }
        }
    }
    problems.sort();
    (best, problems)
}

fn demo_suppliers() -> Vec<Supplier> {
    vec![
        Supplier {
            name: "Alpha",
            latency: Duration::from_millis(80),
            base_cents: 1_200,
            fails_for: &[],
        },
        Supplier {
            name: "Beta",
            latency: Duration::from_millis(30),
            base_cents: 1_150,
            fails_for: &["LMP-001"],
        },
        Supplier {
            name: "Gamma", // cheapest, but too slow
            latency: Duration::from_millis(400),
            base_cents: 900,
            fails_for: &[],
        },
    ]
}

fn money(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

#[tokio::main]
async fn main() {
    let suppliers = demo_suppliers();
    let in_flight = Arc::new(Semaphore::new(2));
    let started = Instant::now();

    for sku in ["MUG-1", "LMP-001"] {
        let (best, problems) = best_quote(
            &suppliers,
            sku,
            Arc::clone(&in_flight),
            Duration::from_millis(200),
        )
        .await;
        match best {
            Some(q) => {
                println!("{sku}: best {} at {}", q.supplier, money(q.cents))
            }
            None => println!("{sku}: no quotes"),
        }
        for p in problems {
            println!("  problem: {p}");
        }
    }
    println!("total time: {:?}", started.elapsed());
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMIT: Duration = Duration::from_millis(200);

    #[tokio::test(start_paused = true)]
    async fn slow_supplier_times_out_and_cheapest_valid_quote_wins() {
        let (best, problems) = best_quote(
            &demo_suppliers(),
            "MUG-1",
            Arc::new(Semaphore::new(3)),
            LIMIT,
        )
        .await;
        assert_eq!(
            best,
            Some(Quote {
                supplier: "Beta",
                cents: 1_200
            })
        );
        assert_eq!(problems, ["Gamma: timed out"]);
    }

    #[tokio::test(start_paused = true)]
    async fn failures_are_reported_not_fatal() {
        let (best, problems) = best_quote(
            &demo_suppliers(),
            "LMP-001",
            Arc::new(Semaphore::new(1)),
            LIMIT,
        )
        .await;
        assert_eq!(
            best,
            Some(Quote {
                supplier: "Alpha",
                cents: 1_270
            })
        );
        assert_eq!(problems, ["Beta: no data for LMP-001", "Gamma: timed out"]);
    }

    #[tokio::test(start_paused = true)]
    async fn generous_timeout_lets_the_cheapest_supplier_win() {
        let (best, problems) = best_quote(
            &demo_suppliers(),
            "MUG-1",
            Arc::new(Semaphore::new(2)),
            Duration::from_secs(1),
        )
        .await;
        assert_eq!(
            best,
            Some(Quote {
                supplier: "Gamma",
                cents: 950
            })
        );
        assert!(problems.is_empty());
    }
}
