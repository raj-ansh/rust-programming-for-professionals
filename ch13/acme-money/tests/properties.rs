//! Property tests: rules that must hold for any input.

use acme_money::{Currency, Money};
use proptest::prelude::*;

proptest! {
    /// Splitting never creates or loses money, and shares differ by at most 1.
    #[test]
    fn allocate_preserves_total(
        minor in -1_000_000_000_i64..1_000_000_000,
        parts in 1_u32..50,
    ) {
        let pieces = Money::from_minor(minor, Currency::Inr).allocate(parts).unwrap();
        prop_assert_eq!(pieces.len(), parts as usize);
        let values: Vec<i64> = pieces.iter().map(Money::minor).collect();
        prop_assert_eq!(values.iter().sum::<i64>(), minor);
        let spread = values.iter().max().unwrap() - values.iter().min().unwrap();
        prop_assert!(spread <= 1);
    }

    /// Whatever we print, we can parse back to the same value.
    #[test]
    fn display_then_parse_round_trips(
        minor in any::<i64>().prop_filter("not MIN", |m| *m != i64::MIN),
    ) {
        let m = Money::from_minor(minor, Currency::Usd);
        let text = m.to_string();
        let number = text.trim_end_matches(" USD");
        prop_assert_eq!(Money::parse(number, Currency::Usd).unwrap(), m);
    }
}
