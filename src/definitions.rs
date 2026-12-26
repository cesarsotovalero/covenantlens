//! The defined terms of a document, and which of them each one uses.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;

use crate::document::Document;

#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    pub term: String,
    /// From the term to the end of its definition.
    pub part: Range<usize>,
    /// The defined terms in the definition, in the order of the text.
    pub uses: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Definitions {
    pub all: BTreeMap<String, Definition>,
}

impl Definitions {
    pub fn read(document: &Document) -> Self {
        static START: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r#"^["“”„]\s*([A-ZÅÄÖ0-9][^"“”„]{1,89}?)\s*["“”]\s*(means|shall mean|has the meaning|is |are |refers to|each |shall have|or ["“”]|and ["“”]|:|in relation|\(|,|avser|betyder|$)"#)
                .expect("valid")
        });
        static CLAUSE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^\d{1,2}(\.\d{1,2})?\.?\s+[A-ZÅÄÖ]").expect("valid"));
        let mut found: Vec<(String, usize)> = Vec::new();
        let mut ends = Vec::new();
        for (start, _, row) in document.lines() {
            if let Some(m) = START.captures(row) {
                found.push((m[1].to_owned(), start));
                ends.push(start);
            } else if CLAUSE.is_match(row) {
                ends.push(start);
            }
        }
        ends.push(document.text.len());
        let mut all = BTreeMap::new();
        for (term, start) in found {
            let end = ends[ends.partition_point(|&end| end <= start)];
            // The summary at the start of a prospectus may define a term as well. The longer text is the real one.
            let part = start..end;
            let known: Option<&Definition> = all.get(&term);
            if known.is_none_or(|known| known.part.len() < part.len()) {
                all.insert(term.clone(), Definition { term, part, uses: Vec::new() });
            }
        }
        let finder = Finder::new(all.keys());
        for definition in all.values_mut() {
            let text = &document.text[definition.part.clone()];
            let from = text.find(&definition.term).map_or(0, |at| at + definition.term.len());
            let mut seen = BTreeSet::from([definition.term.clone()]);
            definition.uses = finder
                .find(&text[from..])
                .into_iter()
                .filter(|(term, _)| seen.insert(term.clone()))
                .map(|(term, _)| term)
                .collect();
        }
        Self { all }
    }

    pub fn get(&self, term: &str) -> Option<&Definition> {
        self.all.get(term)
    }

    /// The first of these terms that the document defines.
    pub fn first(&self, terms: &[&str]) -> Option<&Definition> {
        terms.iter().find_map(|term| self.all.get(*term))
    }

    /// The term and everything that it uses, directly or through others.
    pub fn below(&self, term: &str) -> BTreeSet<&str> {
        let mut seen = BTreeSet::new();
        let mut next = vec![term];
        while let Some(definition) = next.pop().and_then(|term| self.all.get(term)) {
            if seen.insert(definition.term.as_str()) {
                next.extend(definition.uses.iter().map(String::as_str));
            }
        }
        seen
    }
}

/// Finds defined terms in a text, and takes the longest one at each place.
struct Finder {
    terms: Regex,
    known: HashMap<String, String>,
}

impl Finder {
    fn new<'a>(terms: impl Iterator<Item = &'a String>) -> Self {
        let mut terms: Vec<&String> = terms.collect();
        terms.sort_by_key(|term| std::cmp::Reverse(term.len()));
        let known = terms.iter().map(|term| (words(term), (*term).clone())).collect();
        let either: Vec<String> = terms
            .iter()
            .map(|term| regex::escape(term).replace(' ', r"\s+").replace(r"\ ", r"\s+"))
            .collect();
        let terms =
            Regex::new(&format!(r"\b({})(s|es|’s|'s)?\b", either.join("|"))).expect("terms are escaped");
        Self { terms, known }
    }

    fn find(&self, text: &str) -> Vec<(String, Range<usize>)> {
        self.terms
            .captures_iter(text)
            .filter_map(|m| {
                let term = m.get(1)?;
                Some((self.known.get(&words(term.as_str()))?.clone(), term.range()))
            })
            .collect()
    }
}

fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_use_each_other() {
        let document = Document::plain(
            "1. DEFINITIONS\n\
             “EBITDA” means the profit of the Group before Net\n\
             Finance Charges.\n\
             “Group” means the Issuer and its subsidiaries.\n\
             “Leverage Ratio” means the ratio of Net Debt to EBITDA.\n\
             “Net Debt” means the debt of the Group less cash.\n\
             “Net Finance Charges” means interest.\n\
             2. STATUS\n\
             The Bonds rank equally with other debt of the Group.",
        );
        let definitions = Definitions::read(&document);
        assert_eq!(definitions.get("EBITDA").unwrap().uses, ["Group", "Net Finance Charges"]);
        assert_eq!(
            document.quote(&definitions.get("Net Finance Charges").unwrap().part),
            "“Net Finance Charges” means interest."
        );
        let below: Vec<_> = definitions.below("Leverage Ratio").into_iter().collect();
        assert_eq!(below, ["EBITDA", "Group", "Leverage Ratio", "Net Debt", "Net Finance Charges"]);
    }
}
