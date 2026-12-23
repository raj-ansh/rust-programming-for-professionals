//! Exact money arithmetic using integer minor units.
//!
//! Floating-point numbers cannot represent most decimal fractions exactly,
//! so this crate stores amounts as whole numbers of the currency's smallest
//! unit (paise, cents).
//!
//! # Examples
//!
//! ```
//! use acme_money::{Currency, Money};
//!
//! let price = Money::parse("19.99", Currency::Usd)?;
//! let tax = price.percent(8)?;
//! let total = price.checked_add(tax)?;
//! assert_eq!(total.to_string(), "21.59 USD");
//! # Ok::<(), acme_money::MoneyError>(())
//! ```

use std::fmt;

/// Supported currencies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Currency {
    /// Indian rupee (2 decimal places).
    Inr,
    /// US dollar (2 decimal places).
    Usd,
    /// Japanese yen (no decimal places).
    Jpy,
}

impl Currency {
    /// Number of digits after the decimal point.
    pub const fn minor_digits(self) -> u32 {
        match self {
            Currency::Inr | Currency::Usd => 2,
            Currency::Jpy => 0,
        }
    }

    /// ISO 4217 code, for example `"USD"`.
    pub const fn code(self) -> &'static str {
        match self {
            Currency::Inr => "INR",
            Currency::Usd => "USD",
            Currency::Jpy => "JPY",
        }
    }

    const fn scale(self) -> i64 {
        10_i64.pow(self.minor_digits())
    }
}

/// Errors returned by money operations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    /// The two amounts use different currencies.
    #[error("currency mismatch: {0:?} vs {1:?}")]
    CurrencyMismatch(Currency, Currency),
    /// The result does not fit in 64 bits.
    #[error("arithmetic overflow")]
    Overflow,
    /// The text is not a valid amount for the currency.
    #[error("cannot parse amount `{0}`")]
    Parse(String),
    /// [`Money::allocate`] was asked for zero parts.
    #[error("cannot allocate into zero parts")]
    ZeroParts,
}

/// An exact amount of money in one currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Money {
    minor: i64,
    currency: Currency,
}

impl Money {
    /// Creates an amount from minor units (for example, cents).
    ///
    /// ```
    /// use acme_money::{Currency, Money};
    /// assert_eq!(Money::from_minor(1250, Currency::Usd).to_string(), "12.50 USD");
    /// ```
    pub const fn from_minor(minor: i64, currency: Currency) -> Self {
        Money { minor, currency }
    }

    /// The amount in minor units.
    pub const fn minor(&self) -> i64 {
        self.minor
    }

    /// The currency.
    pub const fn currency(&self) -> Currency {
        self.currency
    }

    /// Parses a decimal amount such as `"12.5"`, `"-0.50"` or `"1500"`.
    ///
    /// # Errors
    ///
    /// Returns [`MoneyError::Parse`] if the text is not a plain decimal number,
    /// or has more decimal places than the currency allows, and
    /// [`MoneyError::Overflow`] if it is too large.
    ///
    /// ```
    /// use acme_money::{Currency, Money, MoneyError};
    /// assert_eq!(Money::parse("12.5", Currency::Usd)?.minor(), 1250);
    /// assert!(Money::parse("1.234", Currency::Usd).is_err());   // too many decimals
    /// assert!(Money::parse("10.5", Currency::Jpy).is_err());    // yen has no decimals
    /// # Ok::<(), MoneyError>(())
    /// ```
    pub fn parse(input: &str, currency: Currency) -> Result<Self, MoneyError> {
        let err = || MoneyError::Parse(input.to_string());
        let text = input.trim();
        let (negative, text) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let digits = currency.minor_digits() as usize;
        let (whole, frac) = match text.split_once('.') {
            Some((w, f)) if !f.is_empty() => (w, f),
            Some(_) => return Err(err()), // "12." is not allowed
            None => (text, ""),
        };
        let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty()
            || !all_digits(whole)
            || !all_digits(frac)
            || frac.len() > digits
        {
            return Err(err());
        }

        let whole: i64 = whole.parse().map_err(|_| MoneyError::Overflow)?;
        let frac: i64 = if frac.is_empty() {
            0
        } else {
            // "5" with 2 digits means 50 minor units: pad on the right.
            format!("{frac:0<digits$}").parse().map_err(|_| err())?
        };
        let minor = whole
            .checked_mul(currency.scale())
            .and_then(|w| w.checked_add(frac))
            .ok_or(MoneyError::Overflow)?;
        Ok(Money::from_minor(
            if negative { -minor } else { minor },
            currency,
        ))
    }

    fn same_currency(self, other: Money) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch(self.currency, other.currency))
        }
    }

    /// Adds two amounts of the same currency.
    ///
    /// # Errors
    ///
    /// [`MoneyError::CurrencyMismatch`] or [`MoneyError::Overflow`].
    pub fn checked_add(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        let minor = self
            .minor
            .checked_add(other.minor)
            .ok_or(MoneyError::Overflow)?;
        Ok(Money::from_minor(minor, self.currency))
    }

    /// Subtracts `other` from `self`.
    ///
    /// # Errors
    ///
    /// [`MoneyError::CurrencyMismatch`] or [`MoneyError::Overflow`].
    pub fn checked_sub(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        let minor = self
            .minor
            .checked_sub(other.minor)
            .ok_or(MoneyError::Overflow)?;
        Ok(Money::from_minor(minor, self.currency))
    }

    /// `pct` percent of this amount, rounded half away from zero.
    ///
    /// ```
    /// use acme_money::{Currency, Money};
    /// let price = Money::from_minor(1999, Currency::Inr);       // ₹19.99
    /// assert_eq!(price.percent(18)?.minor(), 360);              // 359.82 rounds to 360
    /// # Ok::<(), acme_money::MoneyError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`MoneyError::Overflow`] if the result does not fit.
    pub fn percent(self, pct: i64) -> Result<Money, MoneyError> {
        let product = i128::from(self.minor) * i128::from(pct);
        let rounded = (product + product.signum() * 50) / 100;
        let minor = i64::try_from(rounded).map_err(|_| MoneyError::Overflow)?;
        Ok(Money::from_minor(minor, self.currency))
    }

    /// Splits the amount into `parts` amounts that differ by at most one minor
    /// unit and add up exactly to the original.
    ///
    /// ```
    /// use acme_money::{Currency, Money};
    /// let parts = Money::parse("100", Currency::Inr)?.allocate(3)?;
    /// let shown: Vec<String> = parts.iter().map(|m| m.to_string()).collect();
    /// assert_eq!(shown, ["33.34 INR", "33.33 INR", "33.33 INR"]);
    /// # Ok::<(), acme_money::MoneyError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`MoneyError::ZeroParts`] if `parts` is zero.
    pub fn allocate(self, parts: u32) -> Result<Vec<Money>, MoneyError> {
        if parts == 0 {
            return Err(MoneyError::ZeroParts);
        }
        let n = i64::from(parts);
        let base = self.minor / n;
        let remainder = self.minor % n; // has the same sign as self.minor
        Ok((0..n)
            .map(|i| {
                let extra = if i < remainder.abs() {
                    remainder.signum()
                } else {
                    0
                };
                Money::from_minor(base + extra, self.currency)
            })
            .collect())
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.minor < 0 { "-" } else { "" };
        let abs = self.minor.unsigned_abs();
        let digits = self.currency.minor_digits();
        let code = self.currency.code();
        if digits == 0 {
            write!(f, "{sign}{abs} {code}")
        } else {
            let scale = 10_u64.pow(digits);
            let width = digits as usize;
            write!(f, "{sign}{}.{:0width$} {code}", abs / scale, abs % scale)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_formats() {
        assert_eq!(
            Money::from_minor(-50, Currency::Usd).to_string(),
            "-0.50 USD"
        );
        assert_eq!(Money::from_minor(5, Currency::Inr).to_string(), "0.05 INR");
        assert_eq!(
            Money::from_minor(1500, Currency::Jpy).to_string(),
            "1500 JPY"
        );
        assert_eq!(
            Money::from_minor(i64::MIN, Currency::Jpy).to_string(),
            "-9223372036854775808 JPY"
        );
    }

    #[test]
    fn parse_rejects_malformed_input() {
        for bad in ["", "-", "abc", "1.2.3", "12.", ".5", "1,000", "+5", "1e3"]
        {
            assert!(
                Money::parse(bad, Currency::Usd).is_err(),
                "should reject {bad:?}"
            );
        }
    }

    #[test]
    fn currencies_cannot_mix() {
        let usd = Money::from_minor(100, Currency::Usd);
        let inr = Money::from_minor(100, Currency::Inr);
        assert_eq!(
            usd.checked_add(inr),
            Err(MoneyError::CurrencyMismatch(Currency::Usd, Currency::Inr))
        );
    }

    #[test]
    fn percent_rounds_half_away_from_zero() {
        let m = |minor| Money::from_minor(minor, Currency::Usd);
        assert_eq!(m(250).percent(1).map(|x| x.minor()), Ok(3)); // 2.5 -> 3
        assert_eq!(m(-250).percent(1).map(|x| x.minor()), Ok(-3)); // -2.5 -> -3
        assert_eq!(m(i64::MAX).percent(200), Err(MoneyError::Overflow));
    }

    #[test]
    fn allocate_negative_and_zero_parts() {
        let parts = Money::from_minor(-100, Currency::Usd)
            .allocate(3)
            .expect("3 parts");
        let minors: Vec<i64> = parts.iter().map(Money::minor).collect();
        assert_eq!(minors, [-34, -33, -33]);
        assert_eq!(
            Money::from_minor(1, Currency::Usd).allocate(0),
            Err(MoneyError::ZeroParts)
        );
    }
}
