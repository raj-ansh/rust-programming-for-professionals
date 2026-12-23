#[derive(Debug, Clone, PartialEq)]
enum OrderState {
    Placed,
    Paid { amount_cents: u64 },
    Packed { amount_cents: u64 },
    Shipped { amount_cents: u64, tracking: String },
    Delivered { amount_cents: u64 },
    Cancelled { refund_due_cents: u64 },
}

impl OrderState {
    fn pay(self, amount_cents: u64) -> Result<Self, String> {
        match self {
            OrderState::Placed if amount_cents > 0 => {
                Ok(OrderState::Paid { amount_cents })
            }
            OrderState::Placed => Err("payment amount must be positive".into()),
            other => Err(format!("cannot pay an order in state {other:?}")),
        }
    }

    fn pack(self) -> Result<Self, String> {
        match self {
            OrderState::Paid { amount_cents } => {
                Ok(OrderState::Packed { amount_cents })
            }
            other => Err(format!("cannot pack an order in state {other:?}")),
        }
    }

    fn ship(self, tracking: &str) -> Result<Self, String> {
        let tracking = tracking.trim();
        match self {
            OrderState::Packed { .. } if tracking.is_empty() => {
                Err("a tracking number is required to ship".into())
            }
            OrderState::Packed { amount_cents } => Ok(OrderState::Shipped {
                amount_cents,
                tracking: tracking.to_string(),
            }),
            other => Err(format!("cannot ship an order in state {other:?}")),
        }
    }

    fn deliver(self) -> Result<Self, String> {
        match self {
            OrderState::Shipped { amount_cents, .. } => {
                Ok(OrderState::Delivered { amount_cents })
            }
            other => Err(format!("cannot deliver an order in state {other:?}")),
        }
    }

    fn cancel(self) -> Result<Self, String> {
        match self {
            OrderState::Placed => Ok(OrderState::Cancelled {
                refund_due_cents: 0,
            }),
            OrderState::Paid { amount_cents }
            | OrderState::Packed { amount_cents } => {
                Ok(OrderState::Cancelled {
                    refund_due_cents: amount_cents,
                })
            }
            other => Err(format!("cannot cancel an order in state {other:?}")),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            OrderState::Placed => "placed",
            OrderState::Paid { .. } => "paid",
            OrderState::Packed { .. } => "packed",
            OrderState::Shipped { .. } => "shipped",
            OrderState::Delivered { .. } => "delivered",
            OrderState::Cancelled { .. } => "cancelled",
        }
    }
}

fn main() {
    // Happy path
    let state = OrderState::Placed;
    let state = state.pay(4_999).unwrap();
    let state = state.pack().unwrap();
    let state = state.ship("TRK-77812").unwrap();
    println!("now: {} -> {state:?}", state.label());
    let state = state.deliver().unwrap();
    println!("now: {}", state.label());

    // Cancelling a paid order records the refund
    let refunded = OrderState::Placed.pay(1_500).and_then(OrderState::cancel);
    println!("{refunded:?}");

    // Invalid transitions produce errors
    println!("{:?}", OrderState::Placed.ship("TRK-1"));
    let packed = OrderState::Placed
        .pay(100)
        .and_then(OrderState::pack)
        .unwrap();
    println!("{:?}", packed.ship("   "));
}
