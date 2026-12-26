//! The terms that CovenantLens reads from every bond, and one way to write each value.
//!
//! The rules, the model, the person who corrects them and the tests all write values the same way, so two readings of
//! a term agree if and only if they are the same text.

use std::ops::Range;

use serde::Serialize;

/// What stands for "the document has no such term".
pub const NONE: &str = "none";

/// How the value of a term is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// A name, as the document writes it.
    Name,
    /// `SE0025159254`
    Isin,
    /// One of a few words.
    Choice(&'static [&'static str]),
    /// In millions: `SEK 1250`. A limit that is only a share of something is `1.75%`.
    Amount,
    /// `2030-06-18`
    Date,
    /// `2.15`, without the sign. An addition without a limit is `no limit`.
    Percent,
    /// `24`
    Months,
    /// Ratios, shares or millions that change with time: `4.9, 4.7 after 12m, 4.5 after 2026-12-31`. The months count
    /// from the first issue date.
    Levels,
}

#[derive(Debug, Clone, Copy, Serialize)]
pub struct Term {
    pub key: &'static str,
    pub name: &'static str,
    pub kind: Kind,
}

const fn term(key: &'static str, name: &'static str, kind: Kind) -> Term {
    Term { key, name, kind }
}

pub const TERMS: [Term; 30] = [
    term("issuer", "Issuer", Kind::Name),
    term("isin", "ISIN", Kind::Isin),
    term("currency", "Currency", Kind::Choice(&["SEK", "EUR", "NOK", "DKK", "USD"])),
    term("initial_amount", "First issue", Kind::Amount),
    term("maximum_amount", "Largest total amount", Kind::Amount),
    term("issue_date", "First issue date", Kind::Date),
    term("maturity", "Final maturity", Kind::Date),
    term("ranking", "Security", Kind::Choice(&["secured", "unsecured"])),
    term("base_rate", "Base rate", Kind::Choice(&["STIBOR", "EURIBOR", "NIBOR", "CIBOR", "fixed"])),
    term("margin", "Margin, or the fixed rate", Kind::Percent),
    term("first_call", "First call, months after issue", Kind::Months),
    term("call_price", "Price at the first call", Kind::Percent),
    term("put_price", "Price after a change of control", Kind::Percent),
    term("control_threshold", "Share that means control", Kind::Percent),
    term("equity_claw", "Early repayment after a listing", Kind::Percent),
    term("maintenance_leverage", "Always: net debt / EBITDA below", Kind::Levels),
    term("maintenance_cover", "Always: interest cover above", Kind::Levels),
    term("maintenance_equity", "Always: equity ratio above", Kind::Levels),
    term("maintenance_cash", "Always: cash above", Kind::Levels),
    term("incurrence_leverage", "For new debt: net debt / EBITDA below", Kind::Levels),
    term("distribution_leverage", "For dividends: net debt / EBITDA below", Kind::Levels),
    term("incurrence_cover", "For new debt: interest cover above", Kind::Levels),
    term("incurrence_equity", "For new debt or dividends: equity ratio above", Kind::Levels),
    term("exceptional_cap", "One-off costs added back, at most", Kind::Percent),
    term("leases", "Leases in net debt", Kind::Choice(&["debt", "not debt"])),
    term("distribution_cap", "Dividends, at most this share of net profit", Kind::Percent),
    term("general_basket", "Any other debt, at most", Kind::Amount),
    term("cross_default", "Unpaid other debt that is a default", Kind::Amount),
    term("annual_report", "Annual report within", Kind::Months),
    term("quarterly_report", "Quarterly report within", Kind::Months),
];

/// A value and the words that it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub value: String,
    /// `None` if the document has no such term.
    pub part: Option<Range<usize>>,
}

/// A number as short as it can be: `2.5`, not `2.50`.
pub fn short(number: f64) -> String {
    let text = format!("{number:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

const UNITS: [&str; 20] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
];
const TENS: [&str; 8] = ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"];

/// The number in "4", "four", "four (4)", "one hundred and one (101.00)" or "three point five (3.50)". Not for amounts
/// of money: a comma stands before the decimals here.
pub fn number(text: &str) -> Option<f64> {
    if let Some(at) = text.find(|c: char| c.is_ascii_digit()) {
        let end = text[at..]
            .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
            .map_or(text.len(), |n| at + n);
        return text[at..end].trim_end_matches(['.', ',']).replace(',', ".").parse().ok();
    }
    let mut total = None;
    for word in text.to_lowercase().split([' ', '-', '\n']) {
        let so_far: f64 = total.unwrap_or(0.0);
        if let Some(units) = UNITS.iter().position(|&unit| unit == word) {
            total = Some(so_far + units as f64);
        } else if let Some(tens) = TENS.iter().position(|&ten| ten == word) {
            total = Some(so_far + 10.0 * (tens + 2) as f64);
        } else if word == "hundred" {
            total = Some(so_far.max(1.0) * 100.0);
        }
    }
    total
}

/// An amount of money in millions. "15,000,000" and "15 million" are both 15.
pub fn millions(text: &str) -> Option<f64> {
    let at = text.find(|c: char| c.is_ascii_digit())?;
    let digits = &text[at..];
    let end = digits
        .find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | ',' | ' ' | '\n' | '\u{a0}')))
        .unwrap_or(digits.len());
    let (digits, unit) =
        (digits[..end].trim_end_matches([' ', '.', ',', '\n']), digits[end..].to_lowercase());
    let groups: Vec<&str> = digits.split(['.', ',', ' ', '\n', '\u{a0}']).collect();
    let whole = groups.len() == 1 || groups[1..].iter().all(|group| group.len() == 3);
    let number: f64 = if whole { groups.concat() } else { digits.replace(',', ".") }.parse().ok()?;
    Some(if unit.starts_with('m') {
        number
    } else if unit.starts_with("billion") || unit.starts_with("bn") {
        number * 1000.0
    } else {
        number / 1e6
    })
}

/// A day as year, month and day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date(pub i32, pub u32, pub u32);

const MONTHS: [&str; 12] =
    ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

impl Date {
    /// Reads "18 June 2025", "June 18, 2025", "31st December 2026" and "2025-06-18".
    pub fn read(text: &str) -> Option<Self> {
        let parts: Vec<&str> =
            text.split([' ', ',', '\n', '-', '\u{a0}']).filter(|part| !part.is_empty()).collect();
        let number = |part: &str| part.trim_end_matches(|c: char| !c.is_ascii_digit()).parse::<u32>().ok();
        let month = |part: &str| {
            let part = part.to_lowercase();
            MONTHS.iter().position(|&m| part.starts_with(m)).map(|at| at as u32 + 1)
        };
        let [a, b, c] = parts[..] else { return None };
        let date = if let Some(month) = month(b) {
            Self(number(c)? as i32, month, number(a)?)
        } else if let Some(month) = month(a) {
            Self(number(c)? as i32, month, number(b)?)
        } else {
            Self(number(a)? as i32, number(b)?, number(c)?)
        };
        ((1990..2100).contains(&date.0) && (1..=12).contains(&date.1) && (1..=31).contains(&date.2))
            .then_some(date)
    }

    pub fn plus_months(self, months: i32) -> Self {
        let count = self.0 * 12 + self.1 as i32 - 1 + months;
        let (year, month) = (count.div_euclid(12), count.rem_euclid(12) as u32 + 1);
        let days = match month {
            2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        Self(year, month, self.2.min(days))
    }

    /// Whole months from this day to a later one.
    pub fn months_to(self, later: Self) -> i32 {
        (later.0 - self.0) * 12 + later.1 as i32 - self.1 as i32 - i32::from(later.2 < self.2)
    }
}

impl std::fmt::Display for Date {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{}-{:02}-{:02}", self.0, self.1, self.2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_in_words_and_digits() {
        for (text, value) in [
            ("four (4)", 4.0),
            ("one hundred and one (101.00)", 101.0),
            ("one hundred and one", 101.0),
            ("twenty-four", 24.0),
            ("three point five (3.50)", 3.5),
            ("102,875", 102.875),
        ] {
            assert_eq!(number(text), Some(value), "{text}");
        }
        assert_eq!(number("each"), None);
    }

    #[test]
    fn amounts_are_in_millions() {
        for (text, value) in [
            ("SEK 1,250,000,000", 1250.0),
            ("EUR 2 500 000", 2.5),
            ("SEK 37.5 million", 37.5),
            ("SEK 1,500 million", 1500.0),
            ("SEK 5,000,000.", 5.0),
        ] {
            assert_eq!(millions(text), Some(value), "{text}");
        }
    }

    #[test]
    fn months_are_counted_on_the_calendar() {
        let issue = Date::read("31 August 2024").unwrap();
        assert_eq!(issue.plus_months(18).to_string(), "2026-02-28");
        assert_eq!(Date::read("June 18, 2025"), Some(Date(2025, 6, 18)));
        assert_eq!(Date(2024, 12, 17).months_to(Date(2026, 6, 17)), 18);
        assert_eq!(Date::read("each financial year"), None);
    }
}
