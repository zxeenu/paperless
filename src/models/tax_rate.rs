use laravel::Enum;
use laravel::db::sqlx::types::uuid;
use laravel::model::model;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::money::Money;

/// What kind of organization a tax applies to: most are `general`; tourism businesses pay more.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TaxCategory {
    General,
    Tourism,
}

impl TaxCategory {
    pub const ALL: [TaxCategory; 2] = [TaxCategory::General, TaxCategory::Tourism];

    pub fn label(self) -> &'static str {
        match self {
            TaxCategory::General => "General",
            TaxCategory::Tourism => "Tourism",
        }
    }
}

/// The tax charged in a region on a category of organization, from `valid_from` until
/// `valid_until`. See `billing::tax`.
#[model]
pub struct TaxRate {
    pub id: uuid::Uuid,
    /// An ISO 3166 country code, such as `MV`.
    pub region: String,
    pub category: TaxCategory,
    /// Shown on charges, such as `GST`.
    pub name: String,
    /// A percentage as written, such as `8.00`.
    pub rate: String,
    pub valid_from: Timestamp,
    /// `None` while it's in force.
    pub valid_until: Option<Timestamp>,

    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl TaxRate {
    /// The rate in hundredths of a percent, for working out tax in whole numbers: `8.00` is 800.
    pub fn hundredths(&self) -> i64 {
        parse_rate(&self.rate).unwrap_or(0)
    }

    /// The tax on `amount`, rounded half up to its currency's smallest unit.
    pub fn on(&self, amount: Money) -> Money {
        tax_on(amount, self.hundredths())
    }
}

/// A percentage as typed, such as `8`, `8.5` or `8.00`, in hundredths of a percent: from 0 to
/// 100, with at most two decimals. `None` for anything else.
pub fn parse_rate(text: &str) -> Option<i64> {
    let text = text.trim();
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    if whole.is_empty() || whole.len() > 3 || fraction.len() > 2 {
        return None;
    }
    if !whole.bytes().chain(fraction.bytes()).all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let hundredths = whole.parse::<i64>().ok()? * 100 + format!("{fraction:0<2}").parse::<i64>().ok()?;

    (hundredths <= 10_000).then_some(hundredths)
}

/// A rate in hundredths of a percent, written with two decimals: 800 is `8.00`.
pub fn format_rate(hundredths: i64) -> String {
    format!("{}.{:02}", hundredths / 100, hundredths % 100)
}

/// `hundredths` of a percent of `amount`, rounded half up.
pub fn tax_on(amount: Money, hundredths: i64) -> Money {
    let scaled = i128::from(amount.minor) * i128::from(hundredths);
    let tax = (scaled + 5_000).div_euclid(10_000);

    Money::new(i64::try_from(tax).unwrap_or(i64::MAX), amount.currency)
}

#[cfg(test)]
mod tests {
    use super::{format_rate, parse_rate, tax_on};
    use crate::money::{Currency, Money};

    #[test]
    fn rates_are_read_exactly() {
        assert_eq!(parse_rate("8"), Some(800));
        assert_eq!(parse_rate("8.5"), Some(850));
        assert_eq!(parse_rate("17.00"), Some(1700));
        assert_eq!(parse_rate("8.125"), None);
        assert_eq!(parse_rate("-8"), None);
        assert_eq!(parse_rate("101"), None);
        assert_eq!(format_rate(800), "8.00");
    }

    #[test]
    fn tax_rounds_half_up_once() {
        let mvr = |minor| Money::new(minor, Currency::Mvr);
        assert_eq!(tax_on(mvr(30_000), 800), mvr(2_400));
        // 8% of 0.06 is 0.0048, which rounds to 0.00; of 0.07, 0.0056 rounds to 0.01.
        assert_eq!(tax_on(mvr(6), 800), mvr(0));
        assert_eq!(tax_on(mvr(7), 800), mvr(1));
        assert_eq!(tax_on(mvr(1_250), 1700), mvr(213));
    }
}
