//! The 14 currencies a price may be typed in (2.8's `CURRENCIES` in `apps/frontend/src/app/settings.ts`):
//! the code settings store, a mark no other currency shares, and the name a menu shows. Spectrum converts
//! between none of them, as 2.8 did: a price is written and read in one currency, and only the mark, the
//! grouping and the yen's and won's whole units differ.

use serde::{Deserialize, Serialize};

/// A currency prices may be typed in. Stored as its code (`"USD"`, `"EUR"`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    #[default]
    Usd,
    Cny,
    Eur,
    Gbp,
    Aud,
    Nzd,
    Cad,
    Sgd,
    Hkd,
    Twd,
    Jpy,
    Krw,
    Inr,
    Chf,
}

impl Currency {
    /// All 14, in 2.8's order.
    pub const ALL: [Self; 14] = [
        Self::Usd,
        Self::Cny,
        Self::Eur,
        Self::Gbp,
        Self::Aud,
        Self::Nzd,
        Self::Cad,
        Self::Sgd,
        Self::Hkd,
        Self::Twd,
        Self::Jpy,
        Self::Krw,
        Self::Inr,
        Self::Chf,
    ];

    /// The code settings store it under.
    pub fn code(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Cny => "CNY",
            Self::Eur => "EUR",
            Self::Gbp => "GBP",
            Self::Aud => "AUD",
            Self::Nzd => "NZD",
            Self::Cad => "CAD",
            Self::Sgd => "SGD",
            Self::Hkd => "HKD",
            Self::Twd => "TWD",
            Self::Jpy => "JPY",
            Self::Krw => "KRW",
            Self::Inr => "INR",
            Self::Chf => "CHF",
        }
    }

    /// Its mark, with the space a number needs after it where the mark is letters (`"CHF "`).
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Usd => "US$",
            Self::Cny => "CN¥",
            Self::Eur => "€",
            Self::Gbp => "£",
            Self::Aud => "A$",
            Self::Nzd => "NZ$",
            Self::Cad => "CA$",
            Self::Sgd => "S$",
            Self::Hkd => "HK$",
            Self::Twd => "NT$",
            Self::Jpy => "JP¥",
            Self::Krw => "₩",
            Self::Inr => "₹",
            Self::Chf => "CHF ",
        }
    }

    /// Its English name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Usd => "US dollar",
            Self::Cny => "Chinese yuan",
            Self::Eur => "Euro",
            Self::Gbp => "British pound",
            Self::Aud => "Australian dollar",
            Self::Nzd => "New Zealand dollar",
            Self::Cad => "Canadian dollar",
            Self::Sgd => "Singapore dollar",
            Self::Hkd => "Hong Kong dollar",
            Self::Twd => "New Taiwan dollar",
            Self::Jpy => "Japanese yen",
            Self::Krw => "South Korean won",
            Self::Inr => "Indian rupee",
            Self::Chf => "Swiss franc",
        }
    }

    /// The name and mark a currency menu shows: `US dollar (US$)`, `Swiss franc (CHF)`.
    pub fn label(self) -> String {
        let (name, mark) = (self.name(), self.symbol().trim());
        format!("{name} ({mark})")
    }

    /// The decimal places of its smallest unit: two, or none for the yen and the won.
    pub fn decimals(self) -> usize {
        match self {
            Self::Jpy | Self::Krw => 0,
            _ => 2,
        }
    }

    /// The currency whose code is `code`, as settings store it.
    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|currency| currency.code() == code)
    }

    /// `amount` in this currency as a price reads it: the mark, thousands grouped with commas and cents
    /// (`US$1,234.50`, `JP¥1,235`, `CHF 0.075`). A zero-decimal price under one unit says "under" it.
    pub fn price(self, amount: f64) -> String {
        let amount = if amount.is_finite() && amount > 0.0 {
            amount
        } else {
            0.0
        };
        let mark = self.symbol();
        if self.decimals() == 0 {
            if amount > 0.0 && amount < 1.0 {
                return format!("under {mark}1");
            }
            let whole = (amount + 0.5).floor();
            return format!("{mark}{}", grouped(&format!("{whole:.0}")));
        }
        let cents = format!("{amount:.2}");
        let exact = cents.parse::<f64>().unwrap_or_default();
        let text = if (exact - amount).abs() < 1e-9 {
            cents
        } else {
            // a finer price, such as US$0.075, reads as it is
            format!("{amount}")
        };
        format!("{mark}{}", grouped(&text))
    }
}

/// `text` with its thousands grouped by commas (`1234.50` → `1,234.50`), as en-AU writes them.
fn grouped(text: &str) -> String {
    let (sign, text) = text
        .strip_prefix('-')
        .map_or(("", text), |rest| ("-", rest));
    let (whole, cents) = text.split_once('.').unwrap_or((text, ""));
    let mut out = String::with_capacity(text.len() + whole.len() / 3 + 1);
    out.push_str(sign);
    for (ix, digit) in whole.chars().enumerate() {
        if ix > 0 && (whole.len() - ix) % 3 == 0 {
            out.push(',');
        }
        out.push(digit);
    }
    if !cents.is_empty() {
        out.push('.');
        out.push_str(cents);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::Currency;

    #[test]
    fn every_currency_reads_a_price_as_2_8_writes_it() {
        let expected = [
            "US$1,234.50",
            "CN¥1,234.50",
            "€1,234.50",
            "£1,234.50",
            "A$1,234.50",
            "NZ$1,234.50",
            "CA$1,234.50",
            "S$1,234.50",
            "HK$1,234.50",
            "NT$1,234.50",
            "JP¥1,235",
            "₩1,235",
            "₹1,234.50",
            "CHF 1,234.50",
        ];
        for (currency, want) in Currency::ALL.iter().zip(expected) {
            assert_eq!(currency.price(1234.5), want, "{}", currency.code());
        }
    }

    #[test]
    fn each_currency_names_itself_and_no_two_share_a_mark() {
        for currency in Currency::ALL {
            assert_eq!(Currency::from_code(currency.code()), Some(currency));
            assert_eq!(
                currency.label(),
                format!("{} ({})", currency.name(), currency.symbol().trim())
            );
            let same = Currency::ALL
                .into_iter()
                .filter(|other| other.symbol() == currency.symbol())
                .count();
            assert_eq!(same, 1, "{currency:?} shares its mark");
        }
        assert_eq!(Currency::from_code("XYZ"), None);
    }

    #[test]
    fn a_price_keeps_a_finer_amount_and_groups_thousands() {
        assert_eq!(Currency::Usd.price(0.0), "US$0.00");
        assert_eq!(Currency::Usd.price(2.0), "US$2.00");
        assert_eq!(Currency::Usd.price(0.075), "US$0.075");
        assert_eq!(Currency::Usd.price(1_234_567.5), "US$1,234,567.50");
        assert_eq!(Currency::Eur.price(0.5), "€0.50");
        assert_eq!(Currency::Chf.price(0.075), "CHF 0.075");
        assert_eq!(Currency::Jpy.price(0.4), "under JP¥1");
        assert_eq!(Currency::Krw.price(0.6), "under ₩1");
        assert_eq!(Currency::Krw.price(1.5), "₩2");
    }
}
