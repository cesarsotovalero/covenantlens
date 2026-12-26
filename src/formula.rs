//! From the words of a definition, such as "EBITDA", to a formula that can be calculated.
//!
//! A definition is a starting number and a list of changes. Each change becomes one of the closed kinds below, with
//! its limit, and keeps the place of its words. What fits no kind stays in the formula as `Unknown`, so that a person
//! sees it.

use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::definitions::{Definition, Definitions};
use crate::document::{Document, pattern};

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
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Cap {
    /// A share of the result, such as 0.1.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub share: Option<f64>,
    /// An amount in millions.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub amount: Option<f64>,
    /// The share is counted on the result before the item is added.
    pub before: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step {
    pub item: Item,
    pub effect: Effect,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<Cap>,
    #[serde(skip)]
    pub part: Range<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Formula {
    pub term: String,
    pub steps: Vec<Step>,
    #[serde(skip)]
    pub part: Range<usize>,
}

pub const EBITDA: [&str; 6] =
    ["EBITDA", "Consolidated EBITDA", "Adjusted EBITDA", "Consolidated Adjusted EBITDA", "Group EBITDA", "Consolidated Pro Forma EBITDA"];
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
        (r"extraordinary|exceptional|non-?recurring|one-?off|items affecting comparability", ExceptionalItems, Add),
        (r"synerg|cost savings", Synergies, Add),
        (r"insurance", Insurance, Add),
        (r"interest.{0,60}(subordinated|shareholder|hybrid|capital securities)", SubordinatedInterest, Add),
        (r"interest (owing|owed|payable) to", GroupInterest, Leave),
        (r"earn-?out", EarnOutChanges, Add),
        (r"debt buy-?backs?", DebtBuybacks, Add),
        (r"incentive|stock option|share option|share-based|option or share|compensation in stock|stock appreciation", ShareBasedPay, Add),
        (r"derivative|hedg|financial instrument", Derivatives, Add),
        (r"arising on (a|any|the) disposal|disposals? of any", Disposals, Add),
        (r"revaluation", Revaluations, Add),
        (r"minority|non-controlling", Minorities, Deduct),
        (r"share of the profits|not part of the group|associate|joint venture", Associates, Add),
        (r"excluding any cost.{0,20}lease", LeaseCosts, Leave),
        (r"lease|rental|premises|ifrs 16", LeaseCosts, Deduct),
        (r"deducting.{0,40}capital(ised)? (operating )?expend", CapitalExpenditure, Deduct),
        (r"restructuring", Restructuring, Add),
        (r"transaction costs?|acquisition costs?|costs? .{0,40}(acquisition|divestment|listing|issue)", TransactionCosts, Add),
        (r"pension", PensionInterest, Add),
        (r"finance charges|finance payments|interest, commission|financial (items|income|expenses?)|net financial|before (deducting )?interest", FinanceCosts, Add),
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
        (r"(borrowed from|owing by|owed to|loans?).{0,40}\bgroup compan|intra-?group", GroupLoans, Leave),
        (r"subordinat|shareholder loan|shareholders? debt|parent company loan", Subordinated, Leave),
        (r"hybrid|capital securities", Hybrids, Leave),
        (r"guarantee|counter-? ?indemnit", Guarantees, Leave),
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
pub fn earnings(document: &Document, definitions: &Definitions) -> Option<Formula> {
    let definition = definitions.first(&EBITDA)?;
    let mut steps = Vec::new();
    let (start, limbs) = limbs(document, definition);
    // "earnings before interest, taxes, depreciation and amortisation" says in one sentence what others list.
    static SHORT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)(earnings|profit|result|income).{0,30}before (deducting )?(net )?(interest|financ).{0,120}(depreciation|amorti[sz]ation)")
    });
    let step = |item, effect, part| Step { item, effect, cap: None, part };
    steps.push(step(Item::Profit, Effect::Start, start.clone()));
    if SHORT.is_match(&document.quote(&start)) {
        for item in [Item::Tax, Item::FinanceCosts, Item::Depreciation] {
            steps.push(step(item, Effect::Add, start.clone()));
        }
    }
    for part in limbs {
        let (item, effect) = classify(&EARNINGS, &document.quote(&part));
        steps.push(Step { item, effect, cap: cap(&document.quote(&part)), part });
    }
    Some(Formula { term: definition.term.clone(), steps, part: definition.part.clone() })
}

/// The formula for net debt that this document defines.
pub fn net_debt(document: &Document, definitions: &Definitions) -> Option<Formula> {
    let definition = definitions.first(&NET_DEBT)?;
    let (start, limbs) = limbs(document, definition);
    let mut steps = vec![Step { item: Item::Debt, effect: Effect::Start, cap: None, part: start.clone() }];
    // Many definitions are one sentence: "debt (excluding a, b and c) less cash". Read it phrase by phrase.
    let parts = if limbs.is_empty() { phrases(document, &start) } else { [phrases(document, &start), limbs].concat() };
    for part in parts {
        let (item, effect) = classify(&DEBT, &document.quote(&part));
        if item != Item::Debt && item != Item::Unknown && steps.iter().all(|s| s.item != item) {
            steps.push(Step { item, effect, cap: None, part });
        }
    }
    Some(Formula { term: definition.term.clone(), steps, part: definition.part.clone() })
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
    let limbs = starts.iter().zip(ends).map(|(&start, end)| trim(document, base + start..base + end)).collect();
    (trim(document, base..base + first), limbs)
}

/// Where (a), (b), (c) and so on start. A point (i) after (h) is a letter, and after (c) it is part of (c).
fn letters(text: &str) -> Vec<usize> {
    static MARKER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[\n:;,] ?(?:and |or )?|\s)\(([a-z])\)\s").expect("valid"));
    let mut starts = Vec::new();
    let mut next = b'a';
    for marker in MARKER.captures_iter(text) {
        let letter = marker.get(1).expect("the pattern has one group");
        // "paragraph (a) above" is not the start of a point.
        let before = text[..letter.start() - 1].trim_end();
        let refers = before.ends_with("paragraph") || before.ends_with("item") || before.ends_with("limb") || before.ends_with("under");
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
        at > colon && text[at..].trim_start_matches(" and").trim_start_matches(" or").trim_start_matches(' ').starts_with('\n')
    }));
    if starts.len() < 3 { Vec::new() } else { starts }
}

/// Parts of a sentence between commas and brackets.
fn phrases(document: &Document, part: &Range<usize>) -> Vec<Range<usize>> {
    static BREAK: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)[,;:()]|\band\b|\bless\b|\bminus\b|\breduced by\b|\bexcluding\b|\bafter deducting\b")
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
    parts.into_iter().map(|p| trim(document, part.start + p.start..part.start + p.end)).filter(|p| p.len() > 3).collect()
}

fn trim(document: &Document, part: Range<usize>) -> Range<usize> {
    let text = &document.text[part.clone()];
    let start = part.start + (text.len() - text.trim_start().len());
    start..(start + text.trim().len()).max(start)
}

/// A limit such as "not exceeding ten (10) per cent. of EBITDA (prior to any adjustments)".
fn cap(words: &str) -> Option<Cap> {
    static SHARE: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)(exceed|not more than|up to|in excess of|maximum|limited to|capped at|higher than|greater than).{0,120}?(\d{1,2}(?:[.,]\d+)?)\)? ?(?:%|per cent)")
    });
    static AMOUNT: LazyLock<Regex> = LazyLock::new(|| {
        pattern(r"(?i)(exceed|not more than|up to|in excess of|maximum|limited to|capped at).{0,80}?(SEK|EUR|NOK|DKK|USD) ?(\d[\d,. ]*\d|\d)( million| m\b)?")
    });
    static BEFORE: LazyLock<Regex> =
        LazyLock::new(|| pattern(r"(?i)(prior to|before) (any |such |making |taking |the )"));
    let share = SHARE.captures(words).and_then(|m| m[2].replace(',', ".").parse::<f64>().ok()).map(|p| p / 100.0);
    let amount = AMOUNT.captures(words).and_then(|m| millions(&m[3], m.get(4).is_some()));
    let after = &words[SHARE.find(words).map_or(0, |m| m.end())..];
    (share.is_some() || amount.is_some()).then(|| Cap { share, amount, before: BEFORE.is_match(after) })
}

/// "15,000,000" and "15 million" are both 15.
pub fn millions(number: &str, already: bool) -> Option<f64> {
    if already {
        return number.replace([',', ' '], ".").parse().ok();
    }
    let digits: String = number.chars().filter(char::is_ascii_digit).collect();
    digits.parse::<f64>().ok().map(|n| n / 1e6)
}
