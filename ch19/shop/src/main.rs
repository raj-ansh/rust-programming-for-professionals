use std::fmt;
use std::time::Duration;
use tokio::task::JoinSet;
use tokio::time::sleep;
use tracing::{debug, info, instrument, warn};
use tracing_subscriber::{EnvFilter, fmt as tfmt, prelude::*};

struct Order {
    id: u64,
    customer: String,
    cents: u64,
    card_token: String, // secret: must never appear in logs
}

/// A hand-written Debug that redacts the token. A derived Debug would
/// print it whenever someone logs `?order`.
impl fmt::Debug for Order {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Order")
            .field("id", &self.id)
            .field("customer", &self.customer)
            .field("cents", &self.cents)
            .field("card_token", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
enum CheckoutError {
    #[error("out of stock: {0}")]
    OutOfStock(String),
    #[error("payment declined: amount over card limit")]
    Declined,
    #[error("invalid card token")]
    InvalidCard,
}

#[instrument(level = "debug")]
async fn reserve_stock(sku: &str, qty: u32) -> Result<(), CheckoutError> {
    sleep(Duration::from_millis(5)).await; // simulated database call
    if sku == "LMP-001" {
        warn!(available = 0, requested = qty, "not enough stock");
        return Err(CheckoutError::OutOfStock(sku.to_string()));
    }
    debug!("stock reserved");
    Ok(())
}

#[instrument(skip(order), fields(cents = order.cents), err)]
async fn charge_card(order: &Order) -> Result<(), CheckoutError> {
    if !order.card_token.starts_with("tok_") {
        return Err(CheckoutError::InvalidCard);
    }
    sleep(Duration::from_millis(20)).await; // simulated payment provider
    if order.cents > 50_000 {
        return Err(CheckoutError::Declined);
    }
    info!("card charged");
    Ok(())
}

#[instrument(
    skip_all,
    fields(order_id = order.id, customer = %order.customer),
    err
)]
async fn checkout(
    order: &Order,
    sku: &str,
    qty: u32,
) -> Result<(), CheckoutError> {
    info!(sku, qty, "checkout started");
    reserve_stock(sku, qty).await?;
    charge_card(order).await?;
    info!(cents = order.cents, "checkout complete");
    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info"));
    let json = std::env::var("LOG_FORMAT").is_ok_and(|v| v == "json");
    let registry = tracing_subscriber::registry().with(filter);
    if json {
        registry.with(tfmt::layer().json()).init();
    } else {
        registry.with(tfmt::layer().with_target(false)).init();
    }
}

fn order(id: u64, customer: &str, cents: u64, token: &str) -> Order {
    Order {
        id,
        customer: customer.to_string(),
        cents,
        card_token: token.to_string(),
    }
}

#[tokio::main]
async fn main() {
    init_tracing();
    info!(
        version = env!("CARGO_PKG_VERSION"),
        "checkout service starting"
    );

    let batch = [
        (order(5001, "Asha", 12_500, "tok_live_a1"), "MUG-1", 2),
        (order(5002, "Ravi", 8_000, "tok_live_b2"), "LMP-001", 1),
        (order(5003, "Meera", 72_000, "tok_live_c3"), "DSK-7", 1),
    ];

    let mut tasks = JoinSet::new();
    for (order, sku, qty) in batch {
        tasks.spawn(async move {
            let ok = checkout(&order, sku, qty).await.is_ok();
            (order.id, ok)
        });
    }

    let mut completed = 0;
    while let Some(joined) = tasks.join_next().await {
        match joined {
            Ok((_, true)) => completed += 1,
            Ok((_, false)) => {} // already logged by #[instrument(err)]
            Err(e) => warn!(error = %e, "checkout task panicked"),
        }
    }
    info!(completed, total = 3, "batch finished");
}
