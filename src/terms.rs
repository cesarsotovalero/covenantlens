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
    /// What the model is asked.
    pub question: &'static str,
}

const fn term(key: &'static str, name: &'static str, kind: Kind, question: &'static str) -> Term {
    Term { key, name, kind, question }
}

pub fn find(key: &str) -> Option<&'static Term> {
    TERMS.iter().find(|term| term.key == key)
}

pub const TERMS: [Term; 30] = [
    term("issuer", "Issuer", Kind::Name, "The full name of the company that issues the bonds, the Issuer."),
    term("isin", "ISIN", Kind::Isin, "The ISIN of the bonds."),
    term(
        "currency",
        "Currency",
        Kind::Choice(&["SEK", "EUR", "NOK", "DKK", "USD"]),
        "The currency of the bonds, as a code of three letters.",
    ),
    term(
        "initial_amount",
        "First issue",
        Kind::Amount,
        "The total nominal amount of the Initial Bonds, or of all bonds if there is only one issue.",
    ),
    term(
        "maximum_amount",
        "Largest total amount",
        Kind::Amount,
        "The largest total nominal amount that the bonds may reach, with all Subsequent Bonds.",
    ),
    term("issue_date", "First issue date", Kind::Date, "The First Issue Date."),
    term(
        "maturity",
        "Final maturity",
        Kind::Date,
        "The Final Maturity Date, as a date or as a time after the First Issue Date.",
    ),
    term(
        "ranking",
        "Security",
        Kind::Choice(&["secured", "unsecured"]),
        "Are the bonds \"secured\" or \"unsecured\" obligations?",
    ),
    term(
        "base_rate",
        "Base rate",
        Kind::Choice(&["STIBOR", "EURIBOR", "NIBOR", "CIBOR", "fixed"]),
        "The reference rate of the interest: STIBOR, EURIBOR, NIBOR or CIBOR. Answer \"fixed\" if the interest rate is fixed.",
    ),
    term(
        "margin",
        "Margin, or the fixed rate",
        Kind::Percent,
        "The margin above the reference rate in per cent per year. For a fixed rate, the rate itself.",
    ),
    term(
        "first_call",
        "First call, months after issue",
        Kind::Months,
        "How many months after the First Issue Date is the First Call Date? Answer 0 if the issuer may redeem at any time from the start without such a date.",
    ),
    term(
        "call_price",
        "Price at the first call",
        Kind::Percent,
        "The price in per cent of the Nominal Amount if the issuer redeems all bonds on the First Call Date.",
    ),
    term(
        "put_price",
        "Price after a change of control",
        Kind::Percent,
        "The price in per cent of the Nominal Amount at which holders can sell their bonds back after a change of control.",
    ),
    term(
        "control_threshold",
        "Share that means control",
        Kind::Percent,
        "The share of votes or shares, in per cent, that makes a change of control.",
    ),
    term(
        "equity_claw",
        "Early repayment after a listing",
        Kind::Percent,
        "The share of the bonds, in per cent, that the issuer may repay with the proceeds of a stock market listing or share issue (equity claw back). Answer \"none\" if there is no such right.",
    ),
    term(
        "maintenance_leverage",
        "Always: net debt / EBITDA below",
        Kind::Levels,
        "Maintenance test, which the issuer must always meet: the highest ratio of net debt to EBITDA (leverage). An incurrence test is no maintenance test. If the bond has only an incurrence test, all answers here are \"none\". If it changes with time, give every level, such as \"3.00, 2.50 after 18 months\".",
    ),
    term(
        "maintenance_cover",
        "Always: interest cover above",
        Kind::Levels,
        "Maintenance test: the lowest interest coverage ratio.",
    ),
    term(
        "maintenance_equity",
        "Always: equity ratio above",
        Kind::Levels,
        "Maintenance test: the lowest equity ratio, in per cent.",
    ),
    term(
        "maintenance_cash",
        "Always: cash above",
        Kind::Levels,
        "Maintenance test: the lowest amount of cash or liquidity, in millions.",
    ),
    term(
        "incurrence_leverage",
        "For new debt: net debt / EBITDA below",
        Kind::Levels,
        "Incurrence test, for new debt: the highest ratio of net debt to EBITDA (leverage). If it changes with time, give every level, such as \"3.00, 2.50 after 18 months\".",
    ),
    term(
        "distribution_leverage",
        "For dividends: net debt / EBITDA below",
        Kind::Levels,
        "Only if dividends or other restricted payments have another leverage level than new debt: that level.",
    ),
    term(
        "incurrence_cover",
        "For new debt: interest cover above",
        Kind::Levels,
        "Incurrence test: the lowest interest coverage ratio.",
    ),
    term(
        "incurrence_equity",
        "For new debt or dividends: equity ratio above",
        Kind::Levels,
        "Incurrence test: the lowest equity ratio, in per cent.",
    ),
    term(
        "exceptional_cap",
        "One-off costs added back, at most",
        Kind::Percent,
        "EBITDA leaves out exceptional, one-off or non-recurring costs. Up to how many per cent of EBITDA? Answer \"no limit\" if they are left out without a limit, and \"none\" if the definition of EBITDA does not mention them.",
    ),
    term(
        "leases",
        "Leases in net debt",
        Kind::Choice(&["debt", "not debt"]),
        "Does net debt count leases that were operating leases before IFRS 16, such as office rents? Answer \"not debt\" if the definitions leave out operating or office leases, or use the accounting rules from before 2019. Otherwise answer \"debt\".",
    ),
    term(
        "distribution_cap",
        "Dividends, at most this share of net profit",
        Kind::Percent,
        "The largest share of the net profit, in per cent, that may be paid as dividends or other restricted payments in a year.",
    ),
    term(
        "general_basket",
        "Any other debt, at most",
        Kind::Amount,
        "The list of permitted debt ends with a general point, for debt that the other points do not permit. What is its largest amount?",
    ),
    term(
        "cross_default",
        "Unpaid other debt that is a default",
        Kind::Amount,
        "The amount of other unpaid Financial Indebtedness below which there is no event of default (cross default or cross acceleration).",
    ),
    term(
        "annual_report",
        "Annual report within",
        Kind::Months,
        "How many months after the end of the financial year must the annual report be published?",
    ),
    term(
        "quarterly_report",
        "Quarterly report within",
        Kind::Months,
        "How many months after the end of a quarter must the interim report be published?",
    ),
];

impl Kind {
    /// What a person or a model wrote, in the way that values are written here. `None` if it is no such value.
    pub fn normal(self, text: &str, issued: Option<Date>) -> Option<String> {
        let text = text.trim().trim_matches('"').trim();
        let lower = text.to_lowercase();
        if matches!(
            lower.as_str(),
            "" | "none" | "null" | "n/a" | "no" | "not applicable" | "not specified" | "-"
        ) {
            return Some(NONE.into());
        }
        match self {
            Self::Name => {
                Some(text.trim_end_matches(['.', ',']).split_whitespace().collect::<Vec<_>>().join(" "))
            }
            Self::Isin => {
                text.split(|c: char| !c.is_ascii_alphanumeric()).find(|part| is_isin(part)).map(str::to_owned)
            }
            // "unsecured" holds "secured", so the longest fit counts.
            Self::Choice(choices) => choices
                .iter()
                .filter(|choice| lower.contains(&choice.to_lowercase()))
                .max_by_key(|choice| choice.len())
                .map(|&choice| choice.to_owned()),
            // "The higher of SEK 50,000,000 and 20 per cent. of EBITDA" counts as the amount.
            Self::Amount => {
                let codes = ["SEK", "EUR", "NOK", "DKK", "USD"];
                match codes.into_iter().find(|code| text.contains(code)) {
                    Some(currency) => {
                        let after = text.split(currency).nth(1).and_then(large);
                        Some(format!("{currency} {}", short(after.or_else(|| large(text))?)))
                    }
                    None if lower.contains('%') || lower.contains("per cent") => {
                        Some(format!("{}%", short(number(text)?)))
                    }
                    None => None,
                }
            }
            Self::Date => {
                let date = Date::read(text).or_else(|| Some(issued?.plus_months(months(text)? as i32)))?;
                Some(date.to_string())
            }
            Self::Percent if lower.contains("no limit") || lower.contains("unlimited") => {
                Some("no limit".into())
            }
            Self::Percent if lower.contains("basis point") => {
                number(text).map(|points| short(points / 100.0))
            }
            Self::Percent => number(text).map(short),
            Self::Months => months(text).map(short),
            Self::Levels => levels(text),
        }
    }
}

fn is_isin(text: &str) -> bool {
    text.len() == 12
        && text[..2].chars().all(|c| c.is_ascii_uppercase())
        && text[2..].chars().all(|c| c.is_ascii_alphanumeric())
        && text.ends_with(|c: char| c.is_ascii_digit())
}

/// An amount in millions, where a small number without a unit is in millions already.
fn large(text: &str) -> Option<f64> {
    let amount = millions(text)?;
    Some(if amount > 0.0 && amount < 0.01 { amount * 1e6 } else { amount })
}

/// "4 months", "120 days", "5 years" and "24" in months.
fn months(text: &str) -> Option<f64> {
    let (count, lower) = (number(text)?, text.to_lowercase());
    Some(if lower.contains("year") && !lower.contains("month") {
        count * 12.0
    } else if lower.contains("day") && !lower.contains("month") {
        (count / 30.0).round()
    } else {
        count
    })
}

/// "3.00:1, 2.75:1 after 24 months" becomes "3, 2.75 after 24m".
fn levels(text: &str) -> Option<String> {
    let mut parts = Vec::new();
    // A comma may stand inside a date or a number, so only a comma before the next level ends a level.
    let pieces = split_levels(text);
    for (at, piece) in pieces.iter().enumerate() {
        let (level, time) =
            piece.split_once(" after ").map_or((piece.as_str(), None), |(level, time)| (level, Some(time)));
        let level =
            if level.contains("SEK") || level.contains("EUR") { large(level)? } else { number(level)? };
        match time {
            None if at == 0 => parts.push(short(level)),
            None => return None,
            Some(time) => {
                let time = Date::read(time.trim()).map(|date| date.to_string());
                let time =
                    time.or_else(|| Some(format!("{}m", short(months(piece.split_once(" after ")?.1)?))))?;
                parts.push(format!("{} after {time}", short(level)));
            }
        }
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// The level that counts on a day. The value is written as `Kind::Levels`.
pub fn level_on(levels: &str, issued: Option<Date>, day: Date) -> Option<f64> {
    let mut now = None;
    for (at, part) in levels.split(", ").enumerate() {
        let (level, start) =
            part.split_once(" after ").map_or((part, None), |(level, start)| (level, Some(start)));
        let begun = match start.map(|start| (start, start.strip_suffix('m'))) {
            None => at == 0,
            Some((_, Some(months))) => {
                issued.is_some_and(|issued| months.parse().is_ok_and(|m| day > issued.plus_months(m)))
            }
            Some((date, None)) => Date::read(date).is_some_and(|start| day > start),
        };
        if begun {
            now = level.parse().ok();
        }
    }
    now
}

fn split_levels(text: &str) -> Vec<String> {
    let mut pieces: Vec<String> = Vec::new();
    for piece in text.split([',', ';']).map(str::trim).filter(|piece| !piece.is_empty()) {
        match pieces.last_mut() {
            Some(last) if !piece.contains(" after ") => *last = format!("{last},{piece}"),
            _ => pieces.push(piece.to_owned()),
        }
    }
    pieces
}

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
    fn values_have_one_form() {
        let issued = Some(Date(2025, 6, 18));
        for (key, text, value) in [
            ("ranking", "senior unsecured", "unsecured"),
            ("leases", "Not debt", "not debt"),
            ("initial_amount", "SEK 1,250,000,000", "SEK 1250"),
            ("cross_default", "EUR 2.5 million", "EUR 2.5"),
            ("general_basket", "1.75 per cent. of total assets", "1.75%"),
            ("maturity", "five (5) years after the First Issue Date", "2030-06-18"),
            ("margin", "8.50 per cent.", "8.5"),
            ("margin", "625 basis points per annum", "6.25"),
            ("general_basket", "the higher of SEK 50,000,000 and 20 per cent. of EBITDA", "SEK 50"),
            ("annual_report", "120 days", "4"),
            (
                "incurrence_leverage",
                "3.00:1, 2.75:1 after 24 months, 2.50:1 after 36 months",
                "3, 2.75 after 24m, 2.5 after 36m",
            ),
            ("maintenance_leverage", "8.00x; 5.50x after June 30, 2027", "8, 5.5 after 2027-06-30"),
            ("maintenance_cash", "SEK 100,000,000", "100"),
            ("equity_claw", "None", "none"),
        ] {
            assert_eq!(find(key).unwrap().kind.normal(text, issued).as_deref(), Some(value), "{key}: {text}");
        }
        assert_eq!(Kind::Isin.normal("the ISIN of the bonds", None), None);
    }

    #[test]
    fn levels_change_with_time() {
        let issued = Some(Date(2024, 12, 30));
        let on = |levels, day| level_on(levels, issued, Date::read(day).unwrap());
        assert_eq!(on("4.9, 4.7 after 12m, 4.5 after 24m", "2025-12-30"), Some(4.9));
        assert_eq!(on("4.9, 4.7 after 12m, 4.5 after 24m", "2025-12-31"), Some(4.7));
        assert_eq!(on("5, 4.5 after 2026-06-30", "2026-09-30"), Some(4.5));
        assert_eq!(on("none", "2026-09-30"), None);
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
