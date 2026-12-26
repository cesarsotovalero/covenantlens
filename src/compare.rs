//! Puts the two readings of a bond side by side, and both next to the right answers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::definitions::Definitions;
use crate::document::{Document, Mark};
use crate::formula::{self, Formula};
use crate::rules::{self, Readings};
use crate::terms::{Date, NONE, TERMS};

/// A value with its words and their page.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Found {
    pub value: String,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub page: Option<usize>,
    #[serde(skip_serializing_if = "String::is_empty", default)]
    pub quote: String,
    /// Where the words stand on the page. Only for an open document.
    #[serde(skip_serializing_if = "Vec::is_empty", skip_deserializing)]
    pub marks: Vec<Mark>,
}

pub type Reader = BTreeMap<String, Found>;

pub fn found(document: &Document, readings: &Readings, marks: bool) -> Reader {
    readings
        .iter()
        .map(|(&key, reading)| {
            let mut found = Found { value: reading.value.clone(), ..Found::default() };
            if let Some(part) = &reading.part {
                found.page = Some(document.page(part.start));
                found.quote = document.short_quote(part);
                if marks {
                    found.marks = document.marks(part);
                }
            }
            (key.to_owned(), found)
        })
        .collect()
}

/// What both readers found in a bond, as kept in `readings/`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Record {
    pub rules: Reader,
    /// How the document calculates EBITDA and net debt.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub earnings: Option<Formula>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub net_debt: Option<Formula>,
    /// The name of the model that filled in the forms.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub model_name: Option<String>,
    #[serde(skip_serializing_if = "Reader::is_empty", default)]
    pub model: Reader,
    /// Answers of the model that could not be used.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", default)]
    pub dropped: BTreeMap<String, String>,
}

impl Record {
    /// What the rules find.
    pub fn read(document: &Document, definitions: &Definitions, marks: bool) -> Self {
        let readings = rules::read(document, definitions);
        let issued = Date::read(&readings["issue_date"].value);
        Self {
            rules: found(document, &readings, marks),
            earnings: formula::earnings(document, definitions, issued),
            net_debt: formula::net_debt(document, definitions, issued),
            ..Self::default()
        }
    }
}

/// A bond with its right answers, as kept in `bonds/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bond {
    /// The name that people know the issuer by.
    pub name: String,
    pub url: String,
    pub sha256: String,
    /// The rules were written without a test on this bond.
    #[serde(default)]
    pub kept_aside: bool,
    pub terms: BTreeMap<String, String>,
}

/// How two readings relate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Both found the same.
    Agree,
    /// They found different values, or only one found something. A person decides.
    Differ,
}

/// Names are often in capital letters on the first page.
pub fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

pub fn status(rules: Option<&Found>, model: Option<&Found>) -> Status {
    match (rules, model) {
        (Some(rules), Some(model)) if same(&rules.value, &model.value) => Status::Agree,
        _ => Status::Differ,
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Score {
    pub terms: usize,
    pub rules_right: usize,
    pub model_right: usize,
    pub agree: usize,
    pub agree_right: usize,
}

impl Score {
    pub fn add(&mut self, right: &str, record: &Record, key: &str) {
        let (rules, model) = (record.rules.get(key), record.model.get(key));
        let is_right =
            |found: Option<&Found>| usize::from(found.is_some_and(|found| same(&found.value, right)));
        self.terms += 1;
        self.rules_right += is_right(rules);
        self.model_right += is_right(model);
        if status(rules, model) == Status::Agree {
            self.agree += 1;
            self.agree_right += is_right(rules);
        }
    }
}

/// The score of all bonds, and of each term, for one half of the bonds.
pub fn score<'a>(
    bonds: impl Iterator<Item = (&'a Bond, &'a Record)>,
) -> (Score, BTreeMap<&'static str, Score>) {
    let mut all = Score::default();
    let mut each: BTreeMap<&str, Score> = BTreeMap::new();
    for (bond, record) in bonds {
        for term in &TERMS {
            let right = bond.terms.get(term.key).map_or(NONE, String::as_str);
            all.add(right, record, term.key);
            each.entry(term.key).or_default().add(right, record, term.key);
        }
    }
    (all, each)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agreement_is_counted_apart_from_being_right() {
        let found = |value: &str| Found { value: value.into(), ..Found::default() };
        let record = Record {
            rules: [
                ("margin".into(), found("5")),
                ("put_price".into(), found("101")),
                ("isin".into(), found("none")),
            ]
            .into(),
            model: [("margin".into(), found("5")), ("put_price".into(), found("100"))].into(),
            ..Record::default()
        };
        let mut score = Score::default();
        score.add("6", &record, "margin");
        score.add("101", &record, "put_price");
        score.add("none", &record, "isin");
        assert_eq!(score, Score { terms: 3, rules_right: 2, model_right: 0, agree: 1, agree_right: 0 });
    }
}
