//! Integration test: build an invoice the way a billing service would.

use acme_money::{Currency, Money, MoneyError};

fn line(price: &str, qty: u32) -> Result<Money, MoneyError> {
    let unit = Money::parse(price, Currency::Inr)?;
    (0..qty).try_fold(Money::from_minor(0, Currency::Inr), |acc, _| {
        acc.checked_add(unit)
    })
}

#[test]
fn invoice_with_gst_and_split_payment() -> Result<(), MoneyError> {
    let subtotal = line("499.00", 2)?.checked_add(line("120.50", 3)?)?; // 998.00 + 361.50
    assert_eq!(subtotal.to_string(), "1359.50 INR");

    let gst = subtotal.percent(18)?; // 244.71
    let total = subtotal.checked_add(gst)?;
    assert_eq!(total.to_string(), "1604.21 INR");

    // Three friends split the bill; nothing is lost to rounding.
    let shares = total.allocate(3)?;
    let zero = Money::from_minor(0, Currency::Inr);
    let back = shares.iter().try_fold(zero, |a, s| a.checked_add(*s))?;
    assert_eq!(back, total);
    Ok(())
}
