//! From the words of a definition, such as "EBITDA", to a formula that can be calculated.
//!
//! A definition is a starting number and a list of changes. Each change becomes one of the closed kinds below, with
//! its limit, and keeps the place of its words. What fits no kind stays in the formula as `Unknown`, so that a person
//! sees it.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::definitions::{Definition, Definitions};
use crate::document::{Document, pattern};
use crate::terms::{Date, NONE, millions};

/// The kinds of numbers that a definition can start with, add or leave out. Costs and debts are positive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Item {
    // Earnings
    Profit,
    Tax,
    FinanceCosts,
    Depreciation,
    ExceptionalItems,
    Restructuring,
    TransactionCosts,
    ShareBasedPay,
    Synergies,
    Derivatives,
    Disposals,
    Revaluations,
    EarnOutChanges,
    DebtBuybacks,
    Minorities,
    Associates,
    Insurance,
    LeaseCosts,
    CapitalExpenditure,
    GroupInterest,
    SubordinatedInterest,
    PensionInterest,
    // Net debt
    Debt,
    Leases,
    Subordinated,
    Hybrids,
    Pensions,
    EarnOuts,
    Hedging,
    Guarantees,
    GroupLoans,
    OwnBonds,
    BondProceeds,
    Cash,
    Unknown,
    // Only in the figures of a company
    /// Profit before tax, finance costs, depreciation and amortisation, as the company reports it.
    Ebitda,
    NetFinanceCosts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// The number that the formula starts with.
    Start,
    Add,
    Deduct,
    /// The definition says that this does not count. Nothing is calculated.
    Leave,
}

/// How much of an item may be added.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Cap {
    /// A share of the result, such as 0.1.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub share: Option<f64>,
    /// An amount in millions.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub amount: Option<f64>,
    /// The share is counted on the result before the item is added.
    pub before: bool,
    /// Of a share and an amount, the higher one counts and not the lower one.
    #[serde(skip_serializing_if = "std::ops::Not::not", default)]
    pub higher: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Step {
    pub item: Item,
    pub effect: Effect,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub cap: Option<Cap>,
    /// The words can also be read in this way. A person has to decide.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub or: Option<Effect>,
    pub page: usize,
    pub quote: String,
    #[serde(skip)]
    pub part: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Formula {
    pub term: String,
    pub steps: Vec<Step>,
}

impl Formula {
    /// The same formula with the choices of a person where the words can be read in two ways.
    pub fn decided(&self, choices: &BTreeMap<Item, Effect>) -> Self {
        let mut formula = self.clone();
        for step in &mut formula.steps {
            if let Some(&choice) = choices.get(&step.item)
                && step.or.take().is_some()
            {
                step.effect = choice;
            }
        }
        formula
    }

    /// The same formula, made to fit terms that a person has checked: how leases count, and the limit on one-off costs.
    pub fn corrected(&self, terms: &BTreeMap<String, String>) -> Self {
        let mut formula = self.clone();
        let mut set = |item: Item, effect: Effect, share: Option<f64>| {
            let at = formula.steps.iter().position(|step| step.item == item).unwrap_or_else(|| {
                let (quote, part) = (String::new(), 0..0);
                formula.steps.push(Step { item, effect, cap: None, or: None, page: 0, quote, part });
                formula.steps.len() - 1
            });
            let step = &mut formula.steps[at];
            step.effect = effect;
            let cap = step.cap.unwrap_or_default();
            step.cap = share.map(|_| Cap { share, ..cap });
        };
        let term = |key: &str| terms.get(key).map(String::as_str);
        if self.steps.first().is_some_and(|step| step.item == Item::Debt) {
            match term("leases") {
                Some("debt") => set(Item::Leases, Effect::Add, None),
                Some("not debt") => set(Item::Leases, Effect::Leave, None),
                _ => {}
            }
        } else {
            match (term("exceptional_cap"), term("exceptional_cap").and_then(|cap| cap.parse::<f64>().ok())) {
                (_, Some(percent)) => set(Item::ExceptionalItems, Effect::Add, Some(percent / 100.0)),
                (Some("no limit"), _) => set(Item::ExceptionalItems, Effect::Add, None),
                (Some(NONE), _) if self.steps.iter().any(|step| step.item == Item::ExceptionalItems) => {
                    set(Item::ExceptionalItems, Effect::Leave, None);
                }
                _ => {}
            }
        }
        formula
    }

    /// Every way in which the formula can be read. The first one takes the words literally.
    pub fn ways(&self) -> Vec<Self> {
        let mut ways = vec![self.clone()];
        for (at, step) in self.steps.iter().enumerate() {
            let Some(other) = step.or else { continue };
            for mut way in ways.clone() {
                way.steps[at].effect = other;
                ways.push(way);
            }
        }
        ways
    }
}

pub const EBITDA: [&str; 6] = [
    "EBITDA",
    "Consolidated EBITDA",
    "Adjusted EBITDA",
    "Consolidated Adjusted EBITDA",
    "Group EBITDA",
    "Consolidated Pro Forma EBITDA",
];
pub const NET_DEBT: [&str; 7] = [
    "Net Interest Bearing Debt",
    "Net Interest-Bearing Debt",
    "Consolidated Net Debt",
    "Net Debt",
    "Total Net Debt",
    "Consolidated Total Net Debt",
    "Consolidated Net Interest Bearing Debt",
];

type Rules = LazyLock<Vec<(Regex, Item, Effect)>>;

fn rules(list: &[(&str, Item, Effect)]) -> Vec<(Regex, Item, Effect)> {
    list.iter().map(|&(words, item, effect)| (pattern(&format!("(?i){words}")), item, effect)).collect()
}

/// The first rule that fits decides, so the special ones stand before the general ones.
static EARNINGS: Rules = LazyLock::new(|| {
    use Effect::{Add, Deduct, Leave};
    use Item::*;
    rules(&[
        (r"^\W*(\(\w+\) )?before (deducting|taking into account)( any| the)?( amount of)? tax", Tax, Add),
        (
            r"extraordinary|exceptional|non-?recurring|one-?off|items affecting comparability",
            ExceptionalItems,
            Add,
        ),
        (r"synerg|cost savings", Synergies, Add),
        (r"insurance", Insurance, Add),
        (r"interest.{0,60}(subordinated|shareholder|hybrid|capital securities)", SubordinatedInterest, Add),
        (r"interest (owing|owed|payable) to", GroupInterest, Leave),
        (r"earn-?out", EarnOutChanges, Add),
        (r"debt buy-?backs?", DebtBuybacks, Add),
        (r"repurchase obligation", Unknown, Deduct),
        (
            r"vesting of|incentive|stock option|share option|share-based|option or share|compensation in stock|stock appreciation",
            ShareBasedPay,
            Add,
        ),
        (r"derivative|hedg|financial instrument", Derivatives, Add),
        (r"arising on (a|any|the) disposal|(disposals?|sale) of (a|any)", Disposals, Add),
        (r"revaluation", Revaluations, Add),
        (r"minority|non-controlling", Minorities, Deduct),
        (r"share of the profits|not part of the group|associate|joint venture", Associates, Add),
        (r"excluding any cost.{0,40}lease", LeaseCosts, Leave),
        (r"leas(e|ing)|rental|premises|ifrs 16", LeaseCosts, Deduct),
        (r"deducting.{0,40}capital(ised)? (operating )?expend", CapitalExpenditure, Deduct),
        (r"restructuring", Restructuring, Add),
        (
            r"transaction costs?|acquisition costs?|costs? .{0,40}(acquisition|divestment|listing|issue)",
            TransactionCosts,
            Add,
        ),
        (r"pension", PensionInterest, Add),
        (
            r"finance charges|finance payments|interest, commission|financial (items|income|expenses?)|net financial|before (deducting )?interest",
            FinanceCosts,
            Add,
        ),
        (r"depreciation|amorti[sz]ation|impairment|depletion", Depreciation, Add),
        (r"\btax(es)?\b", Tax, Add),
    ])
});

static DEBT: Rules = LazyLock::new(|| {
    use Effect::{Add, Deduct, Leave};
    use Item::*;
    rules(&[
        (r"proceeds from the", BondProceeds, Deduct),
        (r"\bcash\b", Cash, Deduct),
        (r"(in respect of|in the case of) finance leases", Debt, Add),
        (
            r"(borrowed from|owing by|owed to|loans?).{0,40}\b(group compan|member)|intra-?group",
            GroupLoans,
            Leave,
        ),
        (r"subordinat|shareholder loan|shareholders? debt|parent company loan", Subordinated, Leave),
        (r"hybrid|capital securities", Hybrids, Leave),
        (r"guarantee|counter-? ?indemnit|letters? of credit", Guarantees, Leave),
        (r"\b(bonds|notes)\b.{0,40}(owned|held)", OwnBonds, Leave),
        (r"pension", Pensions, Leave),
        (r"earn-?out", EarnOuts, Leave),
        (r"hedg|derivative", Hedging, Leave),
        (r"lease|leasing|ifrs 16", Leases, Leave),
        (r"deferred tax|tax liabilit", Unknown, Leave),
        (r"interest[- ]bearing|financial indebtedness|borrowings", Debt, Add),
    ])
});

/// The formula for earnings that this document defines.
pub fn earnings(document: &Document, definitions: &Definitions, issued: Option<Date>) -> Option<Formula> {
    let definition = definitions.first(&EBITDA)?;
    let (start, mut limbs) = limbs(document, definition);
    // "earnings before interest, taxes, depreciation and amortisation" says in one sentence what others list.
    static SHORT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)(earnings|profit|result|income).{0,30}before (deducting )?(net )?(interest|financ).{0,120}(depreciation|amorti[sz]ation)",
        )
    });
    static TAIL: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)\b(but|and|or)? ?(after|before|adjusted|less|plus|excluding|including) ")
    });
    static PROVIDED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)provided that"));
    let mut steps = vec![Step::new(document, Item::Profit, Effect::Start, start.clone())];
    if let Some(m) = SHORT.find(&document.text[start.clone()]) {
        for item in [Item::Tax, Item::FinanceCosts, Item::Depreciation] {
            steps.push(Step::new(document, item, Effect::Add, start.clone()));
        }
        // What stands after that sentence, if there is no list.
        let rest = start.start + m.end()..start.end;
        if limbs.is_empty()
            && let Some(m) = TAIL.find(&document.text[rest.clone()])
        {
            limbs.push(trim(document, rest.start + m.start()..rest.end));
        }
    }
    for part in limbs {
        let words = document.quote(&part);
        let condition = PROVIDED.find(&words).map_or(words.len(), |m| m.start());
        let (item, effect) = classify(&EARNINGS, &words[..condition]);
        // The same change twice is one change.
        if item == Item::Unknown || steps.iter().all(|step| step.item != item) {
            // "Excluding any cost for leases" may mean that the cost does not lower earnings, or that it is taken off.
            // And "what the accounting rules of today call an operating lease" takes nothing off, since IFRS has no
            // such leases after 2018.
            let today = AT_ISSUE.is_match(&words) && issued.is_some_and(|date| date >= Date(2019, 1, 1));
            let or = match (item, effect) {
                (Item::LeaseCosts, Effect::Leave) => Some(Effect::Deduct),
                (Item::LeaseCosts, Effect::Deduct) if today => Some(Effect::Leave),
                _ => None,
            };
            steps.push(Step { cap: cap(&words), or, ..Step::new(document, item, effect, part.clone()) });
        }
        // A point about depreciation may end with a rule about leases.
        if let Some(m) = PROVIDED.find(&document.text[part.clone()])
            && item == Item::Depreciation
        {
            let tail = part.start + m.start()..part.end;
            if classify(&EARNINGS, &document.quote(&tail)).0 == Item::LeaseCosts {
                steps.push(Step::new(document, Item::LeaseCosts, Effect::Deduct, tail));
            }
        }
    }
    if steps.iter().all(|step| step.item != Item::LeaseCosts)
        && let Some((part, or)) = old_rules(document, definitions, issued)
    {
        steps.push(Step { or, ..Step::new(document, Item::LeaseCosts, Effect::Deduct, part) });
    }
    Some(Formula { term: definition.term.clone(), steps })
}

/// Words outside the definition of EBITDA that keep the accounting rules from before IFRS 16. Under those rules the cost
/// of a leased office lowers earnings, and the EBITDA that a company reports today leaves it out. Also gives the other
/// way to read them, if there is one.
fn old_rules(
    document: &Document,
    definitions: &Definitions,
    issued: Option<Date>,
) -> Option<(Range<usize>, Option<Effect>)> {
    static CLAUSES: LazyLock<[Regex; 2]> = LazyLock::new(|| {
        [
            r"(?i)[^.;:]{0,200}IFRS 16[^.;]{0,90}disregarded[^.;]{0,120}",
            r#"(?i)[“"][^“”"]{3,60}[”"] means[^.;]{0,500}frozen GAAP"#,
        ]
        .map(pattern)
    });
    let found = CLAUSES.iter().find_map(|clause| clause.find(&document.text));
    if let Some(m) = found {
        return Some((whole_words(document, m.range()), None));
    }
    let principles = definitions.first(&["Accounting Principles", "IFRS"])?;
    let words = document.quote(&principles.part);
    if AT_ISSUE.is_match(&words) && issued.is_some_and(|date| date < Date(2019, 1, 1)) {
        return Some((principles.part.clone(), None));
    }
    // Swedish rules until the bond is listed, and IFRS from then on.
    let later = words.contains("(IFRS)").then_some(Effect::Leave);
    SWEDISH.is_match(&words).then(|| (principles.part.clone(), later))
}

/// The formula for net debt that this document defines.
pub fn net_debt(document: &Document, definitions: &Definitions, issued: Option<Date>) -> Option<Formula> {
    static LESS: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)^(less|minus|reduced by|after deducting)\b"));
    let definition = definitions.first(&NET_DEBT)?;
    let (start, limbs) = limbs(document, definition);
    let mut steps = vec![Step::new(document, Item::Debt, Effect::Start, start.clone())];
    if let Some((count, part)) = leases(document, definitions, issued) {
        steps.push(Step::new(document, Item::Leases, if count { Effect::Add } else { Effect::Leave }, part));
    }
    // Many definitions are one sentence: "debt (excluding a, b and c) less cash". Read it phrase by phrase.
    let mut less = false;
    let mut include = false;
    for part in [start].iter().chain(&limbs).flat_map(|part| phrases(document, part)) {
        let words = document.quote(&part);
        let (item, effect) = classify(&DEBT, &words);
        less |= LESS.is_match(&words);
        include = words.starts_with("including") || include && !words.starts_with("excluding") && !less;
        let letters = LESS.replace(&words, "").chars().filter(|c| c.is_alphabetic()).count();
        if item == Item::Unknown {
            // Something is taken off the debt that has no kind of its own.
            if less && letters > 8 {
                steps.push(Step::new(document, item, Effect::Deduct, part));
            }
        } else if item != Item::Debt && steps.iter().all(|step| step.item != item) {
            // Bonds that the group itself holds may count like cash.
            let effect = if include && item == Item::OwnBonds { Effect::Deduct } else { effect };
            steps.push(Step::new(document, item, effect, part));
        }
        less &= letters <= 3;
    }
    Some(Formula { term: definition.term.clone(), steps })
}

impl Step {
    fn new(document: &Document, item: Item, effect: Effect, part: Range<usize>) -> Self {
        let quote = document.short_quote(&part);
        Self { item, effect, cap: None, or: None, page: document.page(part.start), quote, part }
    }
}

/// Swedish rules (K2 and K3) leave operating leases out of the balance sheet, as IFRS did before 2019.
static SWEDISH: LazyLock<Regex> = LazyLock::new(|| pattern(r"\bK[23]\b|Swedish GAAP"));

/// The accounting rules of the day on which the bond was issued.
static AT_ISSUE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?i)(?:applicable|applied|in force|in effect)[^.;]{0,60}(?:First )?Issue Date")
});

/// Whether leases that IFRS 16 put on the balance sheet count as net debt, and the words that decide it. The answer is
/// often two definitions away from net debt, and depends on the accounting rules of a certain day.
pub fn leases(
    document: &Document,
    definitions: &Definitions,
    issued: Option<Date>,
) -> Option<(bool, Range<usize>)> {
    static OUT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)(?:exclud|other than|not includ|less|without|deduct|adjust)[^.;]{0,200}?(?:operating leas|office|premises|rental|\bleas(?:es|ing)|IFRS 16)[^.;,]{0,60}",
        )
    });
    static FROZEN: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)[^.;]{0,120}(?:31 December 201[78]|1 January 2019|prior to[^.;]{0,60}IFRS 16|(?:exclud|disregard|without)[^.;]{0,60}IFRS 16)[^.;]{0,60}",
        )
    });
    let find = |rule: &Regex, part: &Range<usize>| {
        rule.find(&document.text[part.clone()])
            .map(|m| whole_words(document, part.start + m.start()..part.start + m.end()))
    };
    let net_debt = definitions.first(&NET_DEBT)?;
    if let Some(part) = find(&OUT, &net_debt.part)
        && !document.quote(&part).to_lowercase().contains("capitalised value")
    {
        return Some((false, part));
    }
    let below = definitions.below(&net_debt.term);
    let names = [
        "Finance Leases",
        "Finance Lease",
        "Capital Lease",
        "Operating Lease",
        "Operating Leases",
        "Financial Indebtedness",
    ];
    let parts: Vec<Range<usize>> = names
        .iter()
        .filter(|&&name| below.contains(name))
        .chain(names[..2].iter().filter(|&&name| !below.contains(name)))
        .filter_map(|name| definitions.get(name))
        .map(|definition| definition.part.clone())
        .collect();
    if let Some(part) = parts.iter().find_map(|part| find(&FROZEN, part)) {
        return Some((false, part));
    }
    if let Some(part) = parts.iter().find_map(|part| find(&AT_ISSUE, part)) {
        let principles = definitions.get("Accounting Principles").map(|definition| definition.part.clone());
        let swedish = principles.iter().chain(&parts).any(|part| find(&SWEDISH, part).is_some());
        let before = issued.is_some_and(|date| date < Date(2019, 1, 1));
        return Some((!swedish && !before, part));
    }
    Some((true, parts.first().cloned().unwrap_or(net_debt.part.clone())))
}

fn classify(rules: &[(Regex, Item, Effect)], words: &str) -> (Item, Effect) {
    rules
        .iter()
        .find(|(rule, ..)| rule.is_match(words))
        .map_or((Item::Unknown, Effect::Leave), |&(_, item, effect)| (item, effect))
}

/// The words before the list, and the points of the list.
fn limbs(document: &Document, definition: &Definition) -> (Range<usize>, Vec<Range<usize>>) {
    let base = definition.part.start;
    let text = &document.text[definition.part.clone()];
    let mut starts = letters(text);
    if starts.len() < 2 {
        starts = points(text);
    }
    let Some(&first) = starts.first() else {
        return (definition.part.clone(), Vec::new());
    };
    let ends = starts.iter().copied().skip(1).chain([text.len()]);
    let limbs =
        starts.iter().zip(ends).map(|(&start, end)| trim(document, base + start..base + end)).collect();
    (trim(document, base..base + first), limbs)
}

/// Where (a), (b), (c) and so on start. A point (i) after (h) is a letter, and after (c) it is part of (c).
fn letters(text: &str) -> Vec<usize> {
    static MARKER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?:^|[\n:;,] ?(?:and |or )?|\s)\(([a-z])\)\s").expect("valid"));
    let mut starts = Vec::new();
    let mut next = b'a';
    for marker in MARKER.captures_iter(text) {
        let letter = marker.get(1).expect("the pattern has one group");
        // "paragraph (a) above" is not the start of a point.
        let before = text[..letter.start() - 1].trim_end();
        let refers = before.ends_with("paragraph")
            || before.ends_with("item")
            || before.ends_with("limb")
            || before.ends_with("under");
        if letter.as_str().as_bytes()[0] == next && !refers {
            starts.push(letter.start() - 1);
            next += 1;
        }
    }
    starts
}

/// Some files draw the letters of a list in a way that leaves no text. Then the points end with a semicolon.
fn points(text: &str) -> Vec<usize> {
    let Some(colon) = text.find(":\n") else { return Vec::new() };
    let mut starts = vec![colon + 2];
    starts.extend(text.match_indices(";").map(|(at, _)| at + 1).filter(|&at| {
        at > colon
            && text[at..]
                .trim_start_matches(" and")
                .trim_start_matches(" or")
                .trim_start_matches(' ')
                .starts_with('\n')
    }));
    if starts.len() < 3 { Vec::new() } else { starts }
}

/// Parts of a sentence between commas and brackets.
fn phrases(document: &Document, part: &Range<usize>) -> Vec<Range<usize>> {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)[,;:()]|\band\b|\bless\b|\bminus\b|\breduced by\b|\bexcluding\b|\bincluding\b|\bafter deducting\b",
        )
    });
    let text = &document.text[part.clone()];
    let mut parts = Vec::new();
    let mut from = 0;
    for m in BREAK.find_iter(text) {
        parts.push(from..m.start());
        from = m.start(); // the word itself says what happens to the phrase
    }
    parts.push(from..text.len());
    // "cash" and "cash equivalents" are cut apart, and a phrase is only looked at once.
    parts
        .into_iter()
        .map(|p| trim(document, part.start + p.start..part.start + p.end))
        .filter(|p| p.len() > 3)
        .collect()
}

/// A pattern with "up to 200 letters" can start in the middle of a word.
fn whole_words(document: &Document, part: Range<usize>) -> Range<usize> {
    let word = document.text[..part.start].trim_end_matches(char::is_alphanumeric).len();
    let inside = document.text[part.clone()].starts_with(char::is_alphanumeric);
    trim(document, if inside { word..part.end } else { part })
}

fn trim(document: &Document, part: Range<usize>) -> Range<usize> {
    let text = &document.text[part.clone()];
    let start = part.start + (text.len() - text.trim_start().len());
    start..(start + text.trim().len()).max(start)
}

/// A limit such as "not exceeding ten (10) per cent. of EBITDA (prior to any adjustments)".
fn cap(words: &str) -> Option<Cap> {
    static SHARE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)(exceed|not more than|up to|in excess of|maximum|limited to|capped at|higher than|greater than).{0,120}?(\d{1,2}(?:[.,]\d+)?)\)? ?(?:%|per cent)",
        )
    });
    static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(
            r"(?i)(exceed|not more than|up to|in excess of|maximum|limited to|capped at).{0,80}?((?:SEK|EUR|NOK|DKK|USD) ?(?:\d[\d,. ]*\d|\d)(?: million| m\b)?)",
        )
    });
    static BEFORE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)(prior to|before) (any |such |making |taking |the )"));
    static HIGHER: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)(higher|greater) of"));
    let share =
        SHARE.captures(words).and_then(|m| m[2].replace(',', ".").parse::<f64>().ok()).map(|p| p / 100.0);
    let amount = AMOUNT.captures(words).and_then(|m| millions(&m[2]));
    let after = &words[SHARE.find(words).map_or(0, |m| m.end())..];
    let (before, higher) = (BEFORE.is_match(after), HIGHER.is_match(words));
    (share.is_some() || amount.is_some()).then_some(Cap { share, amount, before, higher })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(formula: &Formula) -> Vec<(Item, Effect)> {
        formula.steps.iter().map(|step| (step.item, step.effect)).collect()
    }

    #[test]
    fn a_list_becomes_steps() {
        use Effect::*;
        let document = Document::plain(include_str!("../examples/bond/terms.txt"));
        let definitions = Definitions::read(&document);
        let formula = earnings(&document, &definitions, None).unwrap();
        assert_eq!(
            steps(&formula),
            [
                (Item::Profit, Start),
                (Item::Tax, Add),
                (Item::FinanceCosts, Add),
                (Item::Depreciation, Add),
                (Item::ExceptionalItems, Add),
                (Item::LeaseCosts, Leave),
                (Item::Minorities, Deduct),
            ]
        );
        assert_eq!(formula.steps[4].cap, Some(Cap { share: Some(0.1), ..Cap::default() }));
        assert_eq!(formula.steps[5].or, Some(Deduct), "the words can be read in two ways");
    }

    #[test]
    fn a_sentence_becomes_steps() {
        use Effect::*;
        let document = Document::plain(include_str!("../examples/bond/terms.txt"));
        let formula = net_debt(&document, &Definitions::read(&document), None).unwrap();
        let expected = [
            (Item::Debt, Start),
            (Item::Leases, Leave),
            (Item::Subordinated, Leave),
            (Item::Guarantees, Leave),
            (Item::OwnBonds, Leave),
            (Item::Cash, Deduct),
        ];
        assert_eq!(steps(&formula), expected);
    }

    #[test]
    fn a_limit_can_be_the_higher_of_two() {
        let words = "excluding one-off items not exceeding the higher of (i) SEK 5,000,000 and (ii) 10 per cent. of EBITDA";
        let higher = Cap { share: Some(0.1), amount: Some(5.0), before: false, higher: true };
        assert_eq!(cap(words), Some(higher));
        assert_eq!(cap(&words.replace("higher", "lower")), Some(Cap { higher: false, ..higher }));
    }

    #[test]
    fn old_accounting_rules_take_the_cost_of_leases_off() {
        let costs = |rules: &str, year| {
            let text =
                format!("“EBITDA” means the consolidated profit:\n(a) before deducting any tax.\n{rules}\n");
            let document = Document::plain(&text);
            let formula = earnings(&document, &Definitions::read(&document), Some(Date(year, 5, 1))).unwrap();
            formula.steps.into_iter().find(|step| step.item == Item::LeaseCosts).map(|s| (s.effect, s.or))
        };
        let clause = "13.2 Any change that comes from IFRS 16 shall be disregarded for these undertakings.";
        assert_eq!(costs(clause, 2025), Some((Effect::Deduct, None)));
        let on_the_day = "“Accounting Principles” means IFRS as in force on the First Issue Date.";
        assert_eq!(costs(on_the_day, 2018), Some((Effect::Deduct, None)));
        assert_eq!(costs(on_the_day, 2025), None);
        let swedish = "“Accounting Principles” means Swedish GAAP";
        assert_eq!(costs(swedish, 2025), Some((Effect::Deduct, None)));
        let changes = format!("{swedish}, and after the listing the reporting standards (IFRS).");
        assert_eq!(costs(&changes, 2025), Some((Effect::Deduct, Some(Effect::Leave))));
    }

    #[test]
    fn a_sentence_can_end_with_more_changes() {
        let document = Document::plain(
            "“Adjusted EBITDA” means earnings before interest, tax, depreciation and amortisation, but after deducting the \
             cost of any Operating Lease.\n“Net Debt” means borrowings less cash and less Prepaid Harbour Fees.\n",
        );
        let definitions = Definitions::read(&document);
        let last = earnings(&document, &definitions, None).unwrap().steps.pop().unwrap();
        assert_eq!((last.item, last.effect, last.or), (Item::LeaseCosts, Effect::Deduct, None));
        let last = net_debt(&document, &definitions, None).unwrap().steps.pop().unwrap();
        assert_eq!(
            (last.item, last.effect),
            (Item::Unknown, Effect::Deduct),
            "what has no kind stays visible"
        );
    }
}
