//! Money as whole numbers of a currency's smallest unit (laari for MVR), always with its
//! currency. Nothing here goes through floating point; the one division, proration, rounds once.

use std::fmt;

use laravel::Enum;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    Mvr,
    Usd,
}

impl Currency {
    pub const ALL: [Currency; 2] = [Currency::Mvr, Currency::Usd];

    /// How many digits the smallest unit takes after the decimal point.
    pub fn digits(self) -> u32 {
        match self {
            Currency::Mvr | Currency::Usd => 2,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Currency::Mvr => "MVR",
            Currency::Usd => "USD",
        }
    }

    fn unit(self) -> i64 {
        10_i64.pow(self.digits())
    }
}

/// An amount in `currency`'s smallest unit, as stored in `*_minor` columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Money {
    pub minor: i64,
    pub currency: Currency,
}

impl Money {
    pub fn new(minor: i64, currency: Currency) -> Self {
        Self { minor, currency }
    }

    pub fn zero(currency: Currency) -> Self {
        Self::new(0, currency)
    }

    /// Reads an amount as people type it, such as `1250.50` or `1,250.5`, exactly. `None` for
    /// anything else: a sign, more decimals than the currency has, or too large a number.
    pub fn parse(text: &str, currency: Currency) -> Option<Self> {
        let text = text.trim().replace(',', "");
        let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
        let digits = currency.digits() as usize;

        if whole.is_empty() && fraction.is_empty()
            || fraction.len() > digits
            || !whole.bytes().chain(fraction.bytes()).all(|byte| byte.is_ascii_digit())
        {
            return None;
        }

        let whole: i64 = if whole.is_empty() { 0 } else { whole.parse().ok()? };
        let fraction: i64 = format!("{fraction:0<digits$}").parse().unwrap_or(0);

        whole
            .checked_mul(currency.unit())?
            .checked_add(fraction)
            .map(|minor| Self::new(minor, currency))
    }

    /// The sum, or `None` if the currencies differ or it overflows.
    pub fn checked_add(self, other: Money) -> Option<Self> {
        (self.currency == other.currency)
            .then(|| self.minor.checked_add(other.minor))
            .flatten()
            .map(|minor| Self::new(minor, self.currency))
    }

    /// The difference, or `None` if the currencies differ or it overflows.
    pub fn checked_sub(self, other: Money) -> Option<Self> {
        (self.currency == other.currency)
            .then(|| self.minor.checked_sub(other.minor))
            .flatten()
            .map(|minor| Self::new(minor, self.currency))
    }

    /// This amount `quantity` times, or `None` if it overflows.
    pub fn times(self, quantity: i64) -> Option<Self> {
        self.minor
            .checked_mul(quantity)
            .map(|minor| Self::new(minor, self.currency))
    }

    /// Such as `1250.50`, as a form shows it to edit: no grouping, no currency.
    pub fn plain(&self) -> String {
        let unit = self.currency.unit().unsigned_abs();
        let amount = self.minor.unsigned_abs();
        let sign = if self.minor < 0 { "-" } else { "" };
        let digits = self.currency.digits() as usize;

        format!("{sign}{}.{:0digits$}", amount / unit, amount % unit)
    }

    /// `part` of `whole` of this amount, such as the 18 days left of a 30-day term, rounded
    /// once, half away from zero, to the smallest unit. `whole` must be positive.
    pub fn prorate(self, part: i64, whole: i64) -> Self {
        assert!(whole > 0, "prorating over nothing");

        let numerator = i128::from(self.minor) * i128::from(part);
        let whole = i128::from(whole);
        let (quotient, remainder) = (numerator / whole, numerator % whole);
        let rounded = if 2 * remainder.abs() >= whole {
            quotient + numerator.signum()
        } else {
            quotient
        };

        Self::new(
            i64::try_from(rounded).expect("a part no larger than the whole"),
            self.currency,
        )
    }
}

/// Such as `1,250.50 MVR`.
impl fmt::Display for Money {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let unit = self.currency.unit().unsigned_abs();
        let amount = self.minor.unsigned_abs();
        let whole = (amount / unit).to_string();
        let grouped: Vec<String> = whole
            .as_bytes()
            .rchunks(3)
            .rev()
            .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
            .collect();
        let sign = if self.minor < 0 { "-" } else { "" };
        let digits = self.currency.digits() as usize;

        write!(
            formatter,
            "{sign}{}.{:0digits$} {}",
            grouped.join(","),
            amount % unit,
            self.currency.code()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Currency, Money};

    fn mvr(minor: i64) -> Money {
        Money::new(minor, Currency::Mvr)
    }

    #[test]
    fn parses_amounts_exactly() {
        assert_eq!(Money::parse("1250.50", Currency::Mvr), Some(mvr(125_050)));
        assert_eq!(Money::parse("1,250.5", Currency::Mvr), Some(mvr(125_050)));
        assert_eq!(Money::parse(" 0.01 ", Currency::Mvr), Some(mvr(1)));
        assert_eq!(Money::parse(".5", Currency::Mvr), Some(mvr(50)));
        assert_eq!(Money::parse("300", Currency::Mvr), Some(mvr(30_000)));
    }

    #[test]
    fn refuses_what_isnt_an_amount() {
        for text in [
            "",
            ".",
            "1.005",
            "-1",
            "+1",
            "1e3",
            "12.3.4",
            "abc",
            "92233720368547758.08",
        ] {
            assert_eq!(Money::parse(text, Currency::Mvr), None, "{text}");
        }
    }

    #[test]
    fn never_mixes_currencies() {
        let usd = Money::new(100, Currency::Usd);

        assert_eq!(mvr(100).checked_add(usd), None);
        assert_eq!(mvr(100).checked_sub(usd), None);
        assert_eq!(mvr(100).checked_add(mvr(50)), Some(mvr(150)));
        assert_eq!(mvr(i64::MAX).checked_add(mvr(1)), None);
        assert_eq!(mvr(1_500).times(3), Some(mvr(4_500)));
    }

    #[test]
    fn prorates_with_one_rounding_half_up() {
        assert_eq!(mvr(30_000).prorate(18, 30), mvr(18_000));
        // 100 × 1 ÷ 3 = 33.33… rounds down; 100 × 2 ÷ 3 = 66.66… rounds up.
        assert_eq!(mvr(100).prorate(1, 3), mvr(33));
        assert_eq!(mvr(100).prorate(2, 3), mvr(67));
        // Exactly half rounds away from zero.
        assert_eq!(mvr(1).prorate(1, 2), mvr(1));
        assert_eq!(mvr(3).prorate(1, 2), mvr(2));
        assert_eq!(mvr(-3).prorate(1, 2), mvr(-2));
        assert_eq!(mvr(i64::MAX).prorate(365, 365), mvr(i64::MAX));
        assert_eq!(mvr(1_200_000).prorate(0, 365), mvr(0));
    }

    #[test]
    fn shows_amounts_with_their_currency() {
        assert_eq!(mvr(125_050).to_string(), "1,250.50 MVR");
        assert_eq!(mvr(5).to_string(), "0.05 MVR");
        assert_eq!(mvr(-100_000_000).to_string(), "-1,000,000.00 MVR");
        assert_eq!(Money::new(99, Currency::Usd).to_string(), "0.99 USD");
        assert_eq!(mvr(125_050).plain(), "1250.50");
        assert_eq!(Money::parse(&mvr(125_050).plain(), Currency::Mvr), Some(mvr(125_050)));
    }
}
