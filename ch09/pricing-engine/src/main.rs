use std::fmt;

// ---------- Domain types ----------

#[derive(Debug, Clone)]
struct LineItem {
    sku: String,
    category: String,
    unit_price: u64, // in paise
    quantity: u32,
}

impl LineItem {
    fn total(&self) -> u64 {
        self.unit_price * u64::from(self.quantity)
    }
}

#[derive(Debug, Default)]
struct Cart {
    items: Vec<LineItem>,
    coupon: Option<String>,
}

impl Cart {
    fn subtotal(&self) -> u64 {
        self.items.iter().map(LineItem::total).sum()
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Discount {
    label: String,
    amount: u64,
}

// ---------- The extension point ----------

trait PricingRule: fmt::Debug + Send + Sync {
    fn evaluate(&self, cart: &Cart) -> Option<Discount>;
}

// ---------- Rule 1: percentage off a category ----------

#[derive(Debug)]
struct CategoryPercentOff {
    category: String,
    percent: u64,
}

impl PricingRule for CategoryPercentOff {
    fn evaluate(&self, cart: &Cart) -> Option<Discount> {
        let base: u64 = cart
            .items
            .iter()
            .filter(|i| i.category == self.category)
            .map(LineItem::total)
            .sum();
        let amount = base * self.percent / 100;
        (amount > 0).then(|| Discount {
            label: format!("{}% off {}", self.percent, self.category),
            amount,
        })
    }
}

// ---------- Rule 2: buy N get 1 free ----------

#[derive(Debug)]
struct BuyNGetOneFree {
    sku: String,
    n: u32,
}

impl PricingRule for BuyNGetOneFree {
    fn evaluate(&self, cart: &Cart) -> Option<Discount> {
        let item = cart.items.iter().find(|i| i.sku == self.sku)?;
        let free_units = item.quantity / (self.n + 1);
        (free_units > 0).then(|| Discount {
            label: format!(
                "buy {} {} get 1 free (x{free_units})",
                self.n, self.sku
            ),
            amount: item.unit_price * u64::from(free_units),
        })
    }
}

// ---------- Rule 3: coupon with minimum spend ----------

#[derive(Debug)]
struct CouponAmountOff {
    code: String,
    min_subtotal: u64,
    amount: u64,
}

impl PricingRule for CouponAmountOff {
    fn evaluate(&self, cart: &Cart) -> Option<Discount> {
        if let Some(code) = &cart.coupon
            && code.eq_ignore_ascii_case(&self.code)
            && cart.subtotal() >= self.min_subtotal
        {
            Some(Discount {
                label: format!("coupon {}", self.code),
                amount: self.amount,
            })
        } else {
            None
        }
    }
}

// ---------- Factory: build rules from configuration ----------

fn parse_rule(spec: &str) -> Result<Box<dyn PricingRule>, String> {
    let parts: Vec<&str> = spec.split(':').collect();
    let num = |s: &str| s.parse::<u64>().map_err(|e| format!("{spec}: {e}"));
    match parts.as_slice() {
        ["category", cat, pct] => Ok(Box::new(CategoryPercentOff {
            category: cat.to_string(),
            percent: num(pct)?.min(100),
        })),
        ["bogo", sku, n] => Ok(Box::new(BuyNGetOneFree {
            sku: sku.to_string(),
            n: u32::try_from(num(n)?).map_err(|e| e.to_string())?.max(1),
        })),
        ["coupon", code, min, amount] => Ok(Box::new(CouponAmountOff {
            code: code.to_string(),
            min_subtotal: num(min)?,
            amount: num(amount)?,
        })),
        _ => Err(format!("unknown rule spec '{spec}'")),
    }
}

// ---------- The engine ----------

struct PricingEngine {
    rules: Vec<Box<dyn PricingRule>>,
}

struct Receipt {
    subtotal: u64,
    discounts: Vec<Discount>,
    total: u64,
}

impl PricingEngine {
    fn from_config(specs: &[&str]) -> Result<Self, String> {
        let rules = specs
            .iter()
            .map(|s| parse_rule(s))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(PricingEngine { rules })
    }

    fn checkout(&self, cart: &Cart) -> Receipt {
        let subtotal = cart.subtotal();
        let mut remaining = subtotal;
        let mut discounts = Vec::new();
        for rule in &self.rules {
            if let Some(mut d) = rule.evaluate(cart) {
                d.amount = d.amount.min(remaining); // never discount below zero
                if d.amount > 0 {
                    remaining -= d.amount;
                    discounts.push(d);
                }
            }
        }
        Receipt {
            subtotal,
            discounts,
            total: remaining,
        }
    }
}

fn rupees(paise: u64) -> String {
    format!("₹{}.{:02}", paise / 100, paise % 100)
}

impl fmt::Display for Receipt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "Subtotal{:>28}", rupees(self.subtotal))?;
        for d in &self.discounts {
            writeln!(f, "  {:<30} -{}", d.label, rupees(d.amount))?;
        }
        write!(f, "Total{:>31}", rupees(self.total))
    }
}

fn main() {
    let engine = PricingEngine::from_config(&[
        "category:stationery:10",
        "bogo:MUG-1:3",
        "coupon:WINTER:200000:20000",
    ])
    .expect("valid pricing config");

    let cart = Cart {
        items: vec![
            LineItem {
                sku: "PEN-9".into(),
                category: "stationery".into(),
                unit_price: 5_000,
                quantity: 10,
            },
            LineItem {
                sku: "MUG-1".into(),
                category: "kitchen".into(),
                unit_price: 35_000,
                quantity: 8,
            },
        ],
        coupon: Some("winter".into()),
    };

    println!("{}", engine.checkout(&cart));
    println!(
        "{:?}",
        PricingEngine::from_config(&["half-price:everything"]).err()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(sku: &str, cat: &str, price: u64, qty: u32) -> LineItem {
        LineItem {
            sku: sku.into(),
            category: cat.into(),
            unit_price: price,
            quantity: qty,
        }
    }

    #[test]
    fn bogo_counts_free_units() {
        let rule = BuyNGetOneFree {
            sku: "M".into(),
            n: 3,
        };
        let cart = Cart {
            items: vec![item("M", "k", 100, 7)],
            coupon: None,
        };
        // 7 units with "buy 3 get 1": one complete group of 4, so 1 free unit
        assert_eq!(rule.evaluate(&cart).unwrap().amount, 100);
    }

    #[test]
    fn discounts_never_exceed_subtotal() {
        let engine =
            PricingEngine::from_config(&["coupon:BIG:0:999999"]).unwrap();
        let cart = Cart {
            items: vec![item("A", "x", 500, 1)],
            coupon: Some("BIG".into()),
        };
        assert_eq!(engine.checkout(&cart).total, 0);
    }

    #[test]
    fn engine_is_thread_safe() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<PricingEngine>();
    }
}
