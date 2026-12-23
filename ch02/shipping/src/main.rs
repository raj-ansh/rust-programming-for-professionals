const FREE_SHIPPING_THRESHOLD_PAISE: u64 = 5_000 * 100;

/// Rounds grams up to whole kilograms: 1 g -> 1 kg, 1000 g -> 1 kg, 1001 g -> 2 kg.
fn billable_kg(weight_grams: u64) -> u64 {
    weight_grams.div_ceil(1000)
}

/// Returns (base, per_kg) in paise for a zone, or None for an unknown zone.
fn zone_rates(zone: u8) -> Option<(u64, u64)> {
    match zone {
        1 => Some((50 * 100, 20 * 100)),
        2 => Some((150 * 100, 45 * 100)),
        3 => Some((600 * 100, 120 * 100)),
        _ => None,
    }
}

fn shipping_cost(
    zone: u8,
    weight_grams: u64,
    subtotal_paise: u64,
) -> Option<u64> {
    if zone == 1 && subtotal_paise >= FREE_SHIPPING_THRESHOLD_PAISE {
        return Some(0);
    }
    let (base, per_kg) = zone_rates(zone)?;
    let weight_part = per_kg.checked_mul(billable_kg(weight_grams))?;
    base.checked_add(weight_part)
}

fn format_rupees(paise: u64) -> String {
    format!("₹{}.{:02}", paise / 100, paise % 100)
}

fn main() {
    let orders = [
        (1_u8, 2_500_u64, 120_000_u64), // zone, grams, subtotal (paise)
        (1, 800, 600_000),
        (2, 4_200, 250_000),
        (3, 1_001, 900_000),
        (9, 500, 10_000),
    ];

    for (zone, grams, subtotal) in orders {
        match shipping_cost(zone, grams, subtotal) {
            Some(cost) => println!(
                "zone {zone}, {grams} g, subtotal {} -> shipping {}",
                format_rupees(subtotal),
                format_rupees(cost)
            ),
            None => println!("zone {zone}: unknown zone, cannot quote"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_weight_up() {
        assert_eq!(billable_kg(1), 1);
        assert_eq!(billable_kg(1000), 1);
        assert_eq!(billable_kg(1001), 2);
    }

    #[test]
    fn free_shipping_only_in_zone_one() {
        assert_eq!(shipping_cost(1, 5000, 500_000), Some(0));
        assert_ne!(shipping_cost(2, 5000, 500_000), Some(0));
    }

    #[test]
    fn unknown_zone_is_none() {
        assert_eq!(shipping_cost(7, 100, 0), None);
    }

    #[test]
    fn absurd_weight_does_not_wrap() {
        assert_eq!(shipping_cost(3, u64::MAX, 0), None);
    }
}
