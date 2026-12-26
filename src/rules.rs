//! The first reader: reads the terms of a bond with patterns, without any model.
//!
//! Terms and conditions of Swedish bonds follow a few templates, with other words in each. A rule looks for the words
//! that carry the meaning, in the part of the document where they can stand.

use std::collections::BTreeMap;
use std::ops::Range;

use regex::Regex;

use crate::definitions::Definitions;
use crate::document::{Document, pattern};
use crate::formula::{self, Item};
use crate::terms::{Date, NONE, Reading, TERMS, millions, number, short};

pub type Readings = BTreeMap<&'static str, Reading>;

/// "four", "four (4)", "24" or "one hundred and one (101.00)".
const N: &str = r"((?:[a-z-]+ ){0,6}?(?:[a-z-]+ ?)\( ?\d[\d.,]* ?\)|\d[\d.,]*\d|\d|(?:(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|hundred|and)[ -]?)+)";
const PERCENT: &str = r" ?(?:%|per ?cent\.?)";
const AMOUNT: &str =
    r"((?:SEK|EUR|NOK|DKK|USD) ?(?:\d{1,3}(?:[,. ]\d{3}\b)+|\d+(?:[.,]\d+)?)(?: (?:million|billion)|m\b)?)";
const DAY: &str = r"(\d{1,2}(?:st|nd|rd|th)? [A-Z][a-z]+ \d{4}|[A-Z][a-z]+ \d{1,2}, \d{4}|\d{4}-\d{2}-\d{2})";

/// A pattern with `<n>`, `<%>`, `<amount>` and `<day>` in it, for any case.
fn words(text: &str) -> Regex {
    let day = format!("(?-i:{DAY})");
    pattern(&format!(
        "(?is){}",
        text.replace("<%>", PERCENT).replace("<n>", N).replace("<amount>", AMOUNT).replace("<day>", &day)
    ))
}

struct Reader<'a> {
    document: &'a Document,
    definitions: &'a Definitions,
    /// From the first definition to the end.
    body: Range<usize>,
    readings: Readings,
}

pub fn read(document: &Document, definitions: &Definitions) -> Readings {
    let start = definitions.all.values().map(|definition| definition.part.start).min().unwrap_or(0);
    let mut reader =
        Reader { document, definitions, body: start..document.text.len(), readings: Readings::new() };
    reader.parties();
    reader.dates();
    reader.price();
    reader.redemption();
    reader.tests();
    reader.debt();
    reader.reports();
    let mut readings = reader.readings;
    for term in &TERMS {
        readings.entry(term.key).or_insert_with(|| Reading { value: NONE.into(), part: None });
    }
    readings
}

impl Reader<'_> {
    fn text(&self, part: &Range<usize>) -> &str {
        &self.document.text[part.clone()]
    }

    /// The first match in a part of the document: the places of the whole match and of each group.
    fn find(&self, scope: &Range<usize>, text: &str) -> Option<Vec<Range<usize>>> {
        let found = words(text).captures(self.text(scope))?;
        let place =
            |at: usize| found.get(at).map_or(0..0, |m| scope.start + m.start()..scope.start + m.end());
        Some((0..found.len()).map(place).collect())
    }

    /// The first pattern that has a match.
    fn any(&self, scope: &Range<usize>, texts: &[&str]) -> Option<Vec<Range<usize>>> {
        texts.iter().find_map(|text| self.find(scope, text))
    }

    fn definition(&self, terms: &[&str]) -> Option<Range<usize>> {
        self.definitions.first(terms).map(|definition| definition.part.clone())
    }

    fn number(&self, part: &Range<usize>) -> Option<f64> {
        number(self.text(part))
    }

    fn amount(&self, part: &Range<usize>) -> Option<String> {
        let text = self.text(part);
        Some(format!("{} {}", text.get(..3)?.to_uppercase(), short(millions(&text[3..])?)))
    }

    fn set(&mut self, key: &'static str, value: impl Into<String>, part: Range<usize>) {
        self.readings.insert(key, Reading { value: value.into(), part: Some(part) });
    }

    fn date(&self, key: &str) -> Option<Date> {
        Date::read(&self.readings.get(key)?.value)
    }

    fn parties(&mut self) {
        let whole = 0..self.document.text.len();
        if let Some(scope) = self.definition(&["Issuer", "Company"])
            && let Some(m) = self.any(&scope, &[r"means (.{3,80}?\(publ\))", r"means ([^,(]{3,80}),"])
        {
            self.set("issuer", self.document.quote(&m[1]), m[0].clone());
        }
        let number = r"((?-i:[A-Z]{2}\d{10}))\b";
        if let Some(m) = self.any(
            &whole,
            &[
                &format!(
                    r"ISIN (?:code )?(?:of|for) the (?:Initial )?Bonds (?:is|will be|shall be) {number}"
                ),
                &format!(r"ISIN\W+(?:code )?{number}"),
            ],
        ) {
            self.set("isin", self.text(&m[1]).to_owned(), m[0].clone());
        }
        if let Some(m) = self.find(&self.body, r"constitutes? direct.{0,120}?\b(unsecured|secured)\b") {
            self.set("ranking", self.text(&m[1]).to_lowercase(), m[0].clone());
        }
    }

    fn dates(&mut self) {
        let first =
            self.definition(&["First Issue Date", "Issue Date"]).and_then(|scope| self.find(&scope, "<day>"));
        if let Some(m) = first
            && let Some(date) = Date::read(&self.document.quote(&m[1]))
        {
            self.set("issue_date", date.to_string(), m[0].clone());
        }
        let Some(scope) = self.definition(&[
            "Final Maturity Date",
            "Final Redemption Date",
            "Maturity Date",
            "Redemption Date",
        ]) else {
            return;
        };
        if let Some(m) = self.find(&scope, "<day>")
            && let Some(date) = Date::read(&self.document.quote(&m[1]))
        {
            self.set("maturity", date.to_string(), m[0].clone());
        } else if let Some(m) = self.find(&scope, r"<n> (years?|months?) (after|from)")
            && let (Some(count), Some(issue)) = (self.number(&m[1]), self.date("issue_date"))
        {
            let months = count as i32 * if self.text(&m[2]).to_lowercase().starts_with('y') { 12 } else { 1 };
            self.set("maturity", issue.plus_months(months).to_string(), scope);
        }
    }

    fn price(&mut self) {
        let body = self.body.clone();
        if let Some(m) = self.any(
            &body,
            &[
                r"nominal amount of (?:the|all) Initial Bonds.{0,80}? (?:is|are|be|equals?|of) <amount>",
                r"nominal amount of (?:the|all) Bonds.{0,40}? (?:is|are|be|equals?|of) <amount>",
                r"aggregate amount of the (?:bond loan|bonds) will be (?:an amount of )?(?:up to )?<amount>",
            ],
        ) && let Some(value) = self.amount(&m[1])
        {
            self.set("currency", &value[..3], m[1].clone());
            self.set("initial_amount", value, m[0].clone());
        }
        if let Some(m) = self.any(
            &body,
            &[
                r"nominal amount.{0,120}?Subsequent Bonds?[^.]{0,120}? (?:not|never) (?:at any time )?exceed <amount>",
                r"Subsequent Bond Issue.{0,120}? equals <amount>",
                r"maximum [^.]{0,60}?amount of the Bonds [^.]{0,60}?<amount>",
            ],
        ) && let Some(value) = self.amount(&m[1])
        {
            self.set("maximum_amount", value, m[0].clone());
        } else if let Some(first) = self.readings.get("initial_amount").cloned()
            && self.find(&body, r"Subsequent Bond\b").is_none()
        {
            self.readings.insert("maximum_amount", first);
        }

        let rate = self.definition(&["Interest Rate", "Fixed Interest Rate"]);
        let base = self.definition(&["Base Rate"]);
        for scope in [&base, &rate].into_iter().flatten() {
            if let Some(m) = self.find(scope, r"\b((?-i:STIBOR|EURIBOR|NIBOR|CIBOR))\b") {
                self.set("base_rate", self.text(&m[1]).to_owned(), m[0].clone());
                break;
            }
        }
        let margin = self.definition(&["Floating Rate Margin", "Margin", "Initial Margin"]);
        for scope in [&margin, &rate].into_iter().flatten() {
            let Some(m) = self.any(scope, &["<n> ?(<%>)", "<n> (basis points|bps)"]) else { continue };
            let Some(n) = self.number(&m[1]) else { continue };
            let basis_points = self.text(&m[2]).to_lowercase().starts_with('b');
            self.set("margin", short(if basis_points { n / 100.0 } else { n }), m[0].clone());
            if !self.readings.contains_key("base_rate") {
                self.set("base_rate", "fixed", m[0].clone());
            }
            break;
        }
    }

    fn redemption(&mut self) {
        let body = self.body.clone();
        if let Some(scope) = self.definition(&["First Call Date"]) {
            if let Some(m) = self.find(&scope, r"<n> months? (?:after|from|following)")
                && let Some(months) = self.number(&m[1])
            {
                self.set("first_call", short(months), m[0].clone());
            } else if let Some(m) = self.find(&scope, "<day>")
                && let (Some(day), Some(issue)) =
                    (Date::read(&self.document.quote(&m[1])), self.date("issue_date"))
            {
                self.set("first_call", issue.months_to(day).to_string(), m[0].clone());
            }
        } else if let Some(m) =
            self.find(&body, r"redeem.{0,300}?<n> months? (?:prior to|before) the Final Maturity Date")
            && let (Some(months), Some(issue), Some(end)) =
                (self.number(&m[1]), self.date("issue_date"), self.date("maturity"))
        {
            self.set("first_call", (issue.months_to(end) - months as i32).to_string(), m[0].clone());
        } else if let Some(m) =
            self.find(&body, r"Issuer may redeem all.{0,120}?(?:any time|any Business Day|any CSD)")
        {
            self.set("first_call", "0", m[0].clone());
        }
        if let Some(m) = self.any(
            &body,
            &[
                r"<n><%>[^;%]{0,120}?(?:call option|redemption|redeemed)[^;%]{0,60}? (?:on or after|from \(?and including\)?,?) the First Call Date",
                r"(?:on or after|from \(?and including\)?,?|from \(?but excluding\)?,?) the First Call Date[^;]{0,250}?<n><%>",
                r"months (?:prior to|before) the Final Maturity Date.{0,200}?<n><%>",
                r"Issuer may redeem all.{0,500}?<n><%>",
            ],
        ) && let Some(price) = self.number(&m[1])
        {
            self.set("call_price", short(price), m[0].clone());
        }
        if let Some(m) = self.any(
            &body,
            &[
                r"right to request that all.{0,250}? (?:equal to|of|at) <n><%>",
                r"Change of Control[^;]{0,600}?price[^;]{0,60}? (?:equal to|of|at) <n><%>",
            ],
        ) && let Some(price) = self.number(&m[1])
        {
            self.set("put_price", short(price), m[0].clone());
        }
        if let Some(scope) = self.definition(&["Change of Control Event", "Change of Control"])
            && let Some(m) = self.find(&scope, "(?:more than |exceeding |at least )?<n><%>")
            && let Some(share) = self.number(&m[1])
        {
            self.set("control_threshold", short(share), m[0].clone());
        }
        if let Some(m) = self.find(
            &body,
            r"(?:equity claw|Equity Listing Event|Initial Public Offering|\bIPO\b)[^%]{0,500}?(?:repay|redeem|redemption|repayment)[^%]{0,200}?<n><%>",
        ) && let Some(share) = self.number(&m[1]).filter(|&share| share < 100.0)
        {
            self.set("equity_claw", short(share), m[0].clone());
        }
    }

    fn tests(&mut self) {
        let body = self.body.clone();
        let heads = [
            (
                "maintenance",
                [
                    "Maintenance (?:Test|Covenants?) (?:is|are) (?:met|satisfied|fulfilled) (?:if|provided)",
                    r"\n(?:\d[\d.]* )?Maintenance (?:Test|Covenants?) ?\n",
                ],
            ),
            (
                "incurrence",
                [
                    "Incurrence Test (?:is|shall be) (?:met|satisfied|fulfilled) (?:if|provided)",
                    "Incurrence Test. means",
                ],
            ),
        ];
        for (kind, patterns) in heads {
            let Some(m) = self.any(&body, &patterns) else { continue };
            let from = m[0].end;
            let mut scope = from..self.document.text.floor_char_boundary(from + 2500);
            if let Some(end) = self.any(
                &scope,
                &[
                    r"\n(?:\d[\d.]* )?(?:Incurrence Test|Testing of|Test dates|Equity Cure|Calculation)",
                    r"\n\d{1,2}(?:\.\d{1,2})* (?-i:[A-Z])[a-z]+",
                ],
            ) {
                scope.end = end[0].start;
            }
            for (measure, purpose, value, part) in self.levels(&scope) {
                let key = match (kind, purpose, measure) {
                    ("maintenance", _, Measure::Leverage) => "maintenance_leverage",
                    ("maintenance", _, Measure::Cover) => "maintenance_cover",
                    ("maintenance", _, Measure::Equity) => "maintenance_equity",
                    ("maintenance", _, Measure::Cash) => "maintenance_cash",
                    (_, Purpose::Dividend, Measure::Leverage) => "distribution_leverage",
                    (_, _, Measure::Leverage) => "incurrence_leverage",
                    (_, _, Measure::Cover) => "incurrence_cover",
                    (_, _, Measure::Equity) => "incurrence_equity",
                    (_, _, Measure::Cash) => continue,
                };
                if !self.readings.contains_key(key) {
                    self.set(key, value, part);
                }
            }
        }
        // A level for dividends is only separate if there is another one for new debt.
        if !self.readings.contains_key("incurrence_leverage")
            && let Some(reading) = self.readings.remove("distribution_leverage")
        {
            self.readings.insert("incurrence_leverage", reading);
        }
    }

    /// Goes through a test from left to right. A level belongs to the last measure and purpose named before it.
    fn levels(&self, scope: &Range<usize>) -> Vec<(Measure, Purpose, String, Range<usize>)> {
        let token = words(&format!(
            r"(?P<cover>Interest Cover(?:age)?(?: Ratio)?|EBITDA to (?:Consolidated )?(?:Net )?(?:Finance|Interest)|ratio of EBITDA)|(?P<leverage>Leverage|Net (?:Interest.Bearing )?Debt)|(?P<equity>Equity Ratio|Adjusted Equity|Equity to)|(?P<cash>Liquidity|\bcash\b)|(?P<dividend>Restricted Payment|dividend|distribution)|(?P<debt>incurrence of (?:new )?Financial Indebtedness)|(?P<ratio>\d{{1,2}}(?:[.,]\d{{1,2}})? ?(?:: ?1(?:[.,]0+)?|x\b| times)|\(\d{{1,2}}[.,]\d{{1,2}}\))|(?P<share>\d{{1,2}}(?:[.,]\d+)?\)?{PERCENT})|(?P<money>{AMOUNT})"
        ));
        let text = self.text(scope);
        let mut measure = None;
        let mut purpose = Purpose::Debt;
        let mut found: Vec<(Measure, Purpose, Vec<(f64, Range<usize>)>)> = Vec::new();
        for m in token.captures_iter(text) {
            let named = |name: &str| m.name(name).is_some();
            let (value, fits): (_, fn(Measure) -> bool) = if named("cover") {
                measure = Some(Measure::Cover);
                continue;
            } else if named("leverage") {
                measure = Some(Measure::Leverage);
                continue;
            } else if named("equity") {
                measure = Some(Measure::Equity);
                continue;
            } else if named("cash") {
                measure = Some(Measure::Cash);
                continue;
            } else if named("dividend") {
                purpose = Purpose::Dividend;
                continue;
            } else if named("debt") {
                purpose = Purpose::Debt;
                continue;
            } else if let Some(ratio) = m.name("ratio") {
                (number(ratio.as_str()), |m| matches!(m, Measure::Leverage | Measure::Cover))
            } else if let Some(share) = m.name("share") {
                (number(share.as_str()), |m| m == Measure::Equity)
            } else {
                (m.name("money").and_then(|a| millions(&a.as_str()[3..])), |m| m == Measure::Cash)
            };
            let (Some(value), Some(measure)) = (value, measure.filter(|&m| fits(m))) else { continue };
            let whole = m.get(0).expect("group 0 is the match").range();
            match found.iter_mut().find(|(m, p, _)| (*m, *p) == (measure, purpose)) {
                Some((.., levels)) => levels.push((value, whole)),
                None => found.push((measure, purpose, vec![(value, whole)])),
            }
        }
        let after = words(
            r"(?:from|after|commencing on|starting)[ ,(]*(?:but excluding|and including|excluding|including)?[ ,)]*(?:the date (?:falling|which is|that is)|<day>)?(?: <n> months?)?",
        );
        let until = words(
            r"(?:until|up to|to|ending on)[ ,(]*(?:but excluding|and including|excluding|including)?[ ,)]*(?:the date (?:falling|which is|that is) (?:on the )?<n> months|<day>)",
        );
        found
            .into_iter()
            .map(|(measure, purpose, levels)| {
                let mut value = String::new();
                let mut previous_end = None;
                for (at, (level, place)) in levels.iter().enumerate() {
                    let end = levels.get(at + 1).map_or(text.len(), |next| next.1.start).min(place.end + 400);
                    let period = text.get(place.start..end).unwrap_or(&text[place.clone()]);
                    let point = |m: regex::Captures, day: usize, months: usize| {
                        m.get(day)
                            .and_then(|d| {
                                Date::read(&d.as_str().split_whitespace().collect::<Vec<_>>().join(" "))
                            })
                            .map(|d| d.to_string())
                            .or_else(|| {
                                m.get(months)
                                    .and_then(|n| number(n.as_str()))
                                    .map(|n| format!("{}m", short(n)))
                            })
                    };
                    let start = after.captures(period).and_then(|m| point(m, 1, 2)).or(previous_end.take());
                    previous_end = until.captures(period).and_then(|m| point(m, 2, 1));
                    if at == 0 {
                        value = short(*level);
                    } else if let Some(start) = start {
                        value += &format!(", {} after {start}", short(*level));
                    }
                }
                let last = levels.last().map_or(0, |l| l.1.end);
                let part = scope.start + levels[0].1.start..scope.start + last;
                (measure, purpose, value, part)
            })
            .collect()
    }

    fn debt(&mut self) {
        let body = self.body.clone();
        if let Some(earnings) = formula::earnings(self.document, self.definitions)
            && let Some(step) = earnings.steps.iter().find(|step| step.item == Item::ExceptionalItems)
        {
            let share =
                step.cap.and_then(|cap| cap.share).map_or("no limit".into(), |share| short(share * 100.0));
            self.set("exceptional_cap", share, step.part.clone());
        }
        self.leases();
        if let Some(m) = self.find(&body, r"<n><%> of (?:the )?[^.;]{0,60}?net (?:profits?|income|results?)")
            && let Some(share) = self.number(&m[1])
        {
            self.set("distribution_cap", short(share), m[0].clone());
        }
        let scope = self
            .definition(&["Permitted Debt", "Permitted Financial Indebtedness", "Permitted Indebtedness"])
            .unwrap_or(body.clone());
        if let Some(m) = self.any(
            &scope,
            &[
                r"not (?:otherwise )?(?:permitted|covered|allowed) (?:by|under|pursuant to|in) (?:any of )?(?:the )?(?:paragraphs|items|limbs|sub-?paragraphs|\(a\))[^;]{0,250}?(?:<amount>|<n><%>)",
                r"not (?:otherwise )?(?:permitted|covered|allowed)[^;]{0,250}?(?:<amount>|<n><%>)",
                r"other(?:wise)? [^;]{0,300}?<amount>",
            ],
        ) {
            let value = if m[1].is_empty() { self.number(&m[2]).map(|n| format!("{}%", short(n))) } else { self.amount(&m[1]) };
            if let Some(value) = value {
                self.set("general_basket", value, m[0].clone());
            }
        }
        if let Some(m) = self.any(
            &body,
            &[
                r"(?:default|payable|due|fallen).{0,600}?(?:amount|aggregate) of (?:such |all |any |the )?Financial Indebtedness[^;]{0,250}? (?:less|exceed\w*|lower|below|more|greater|least)\b[^;]{0,30}?<amount>",
                r"Cross.(?:default|payment|acceleration).{0,1200}?<amount>",
            ],
        ) && let Some(value) = self.amount(&m[1])
        {
            self.set("cross_default", value, m[0].clone());
        }
    }

    /// Whether leases that IFRS 16 put on the balance sheet count as debt. The answer is often three definitions away.
    fn leases(&mut self) {
        let Some(net_debt) = self.definitions.first(&formula::NET_DEBT) else { return };
        let below = self.definitions.below(&net_debt.term);
        let out = r"(?:exclud|other than|not includ|less|without|deduct|adjust)[^.;]{0,200}?(?:operating leas|office|premises|rental|\bleas(?:es|ing)|IFRS 16)[^.;,]{0,60}";
        if let Some(m) = self.find(&net_debt.part, out)
            && !self.text(&m[0]).to_lowercase().contains("capitalised value")
        {
            return self.set("leases", "not debt", m[0].clone());
        }
        let frozen = r"(?:[^.;]{0,120}(?:31 December 201[78]|1 January 2019|prior to[^.;]{0,60}IFRS 16|(?:exclud|disregard|without)[^.;]{0,60}IFRS 16)[^.;]{0,60})";
        let at_issue = r"(?:applicable|applied|in force|in effect)[^.;]{0,60}(?:First )?Issue Date";
        let leases: Vec<Range<usize>> = [
            "Finance Leases",
            "Finance Lease",
            "Capital Lease",
            "Operating Lease",
            "Operating Leases",
            "Financial Indebtedness",
        ]
        .iter()
        .filter(|term| below.contains(*term))
        .filter_map(|term| self.definition(&[term]))
        .chain(self.definition(&["Finance Leases", "Finance Lease"]))
        .collect();
        for part in &leases {
            if let Some(m) = self.find(part, frozen) {
                return self.set("leases", "not debt", m[0].clone());
            }
        }
        // Swedish rules (K2 and K3) leave operating leases out of the balance sheet, as IFRS did before 2019.
        let swedish = |part: &Range<usize>| self.find(part, r"\bK[23]\b|Swedish GAAP").is_some();
        let principles = self.definition(&["Accounting Principles"]);
        let ifrs = !principles.iter().chain(&leases).any(swedish);
        let before = self.date("issue_date").is_some_and(|date| date < Date(2019, 1, 1));
        for part in &leases {
            if let Some(m) = self.find(part, at_issue) {
                return self.set("leases", if ifrs && !before { "debt" } else { "not debt" }, m[0].clone());
            }
        }
        let part = leases.first().cloned().unwrap_or(net_debt.part.clone());
        self.set("leases", "debt", part);
    }

    fn reports(&mut self) {
        let body = self.body.clone();
        for (key, period) in [
            ("annual_report", r"(?:each|every|the|its|any)(?: \w+)? financial year"),
            (
                "quarterly_report",
                r"(?:each|every|the|any)(?: \w+){0,3}? (?:quarter|interim period|reporting period|financial quarter)",
            ),
        ] {
            let text = format!(
                r"<n> (?:calendar )?(months?|days?) (?:after|from|following|of) (?:the )?(?:end|expiry|expiration) of {period}"
            );
            if let Some(m) = self.find(&body, &text)
                && let Some(count) = self.number(&m[1])
            {
                let days = self.text(&m[2]).to_lowercase().starts_with('d');
                self.set(key, short(if days { (count / 30.0).round() } else { count }), m[0].clone());
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Measure {
    Leverage,
    Cover,
    Equity,
    Cash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
    Debt,
    Dividend,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_terms_of_the_example_are_read() {
        let document = Document::plain(include_str!("../examples/bond/terms.txt"));
        let readings = read(&document, &Definitions::read(&document));
        let expected = [
            ("issuer", "Exempelbolaget AB (publ)"),
            ("isin", "SE0000000001"),
            ("currency", "SEK"),
            ("initial_amount", "SEK 400"),
            ("maximum_amount", "SEK 600"),
            ("issue_date", "2025-05-15"),
            ("maturity", "2029-05-15"),
            ("ranking", "secured"),
            ("base_rate", "STIBOR"),
            ("margin", "6.25"),
            ("first_call", "24"),
            ("call_price", "103.125"),
            ("put_price", "101"),
            ("control_threshold", "50"),
            ("equity_claw", "30"),
            ("maintenance_leverage", "5.5, 5 after 2026-12-31"),
            ("maintenance_cover", NONE),
            ("maintenance_equity", NONE),
            ("maintenance_cash", "50"),
            ("incurrence_leverage", "4, 3.5 after 24m"),
            ("distribution_leverage", NONE),
            ("incurrence_cover", "2"),
            ("incurrence_equity", NONE),
            ("exceptional_cap", "10"),
            ("leases", "not debt"),
            ("distribution_cap", "50"),
            ("general_basket", "SEK 20"),
            ("cross_default", "SEK 15"),
            ("annual_report", "4"),
            ("quarterly_report", "2"),
        ];
        for (key, value) in expected {
            assert_eq!(readings[key].value, value, "{key}");
            assert_eq!(readings[key].part.is_none(), value == NONE, "{key} needs its words");
        }
    }
}
