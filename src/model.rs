//! The second reader: a language model that fills in short forms.
//!
//! It does not see the first reader or its result. For each form it gets the few passages that hold the most words
//! about the subject, and answers every question with a value and the words that show it. The code then looks for those
//! words in the document, and drops an answer if they are not there. This part only writes the questions and reads the
//! answers. The program and the web page each have their own way to ask a model.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::LazyLock;

use regex::Regex;
use serde::Serialize;

use crate::document::{Document, pattern};
use crate::rules::Readings;
use crate::terms::{self, Date, NONE, Reading};

const TASK: &str = "You read the terms and conditions of a bond. Answer the questions from the excerpts only.

Reply with one JSON object and nothing else. It has one entry for each question, under the name of the question:
{\"name\": {\"quote\": \"...\", \"value\": \"...\"}}

quote: the words of the excerpts that show the value, copied exactly, at most 30 words.
value: the answer, as short as possible, such as \"SEK 300,000,000\", \"24 months\", \"101 per cent\" or \"18 June 2025\".
If a level changes with time, write the first level and then each change: \"4.00, 3.50 after 12 months, 3.00 after 31 December 2026\".
If the excerpts don't answer a question, the quote is \"\" and the value is \"none\". Many bonds don't have every term.
Do not calculate and do not guess.";

/// Questions about one subject, and the words that lead to it.
struct Subject {
    name: &'static str,
    keys: &'static [&'static str],
    /// Each has a weight. A passage counts each of them once.
    words: &'static [(&'static str, u32)],
    /// Words of a passage that belongs to another subject, unless it also has the name of this one.
    not: Option<&'static str>,
}

const SUBJECTS: [Subject; 9] = [
    Subject {
        name: "issue",
        keys: &["issuer", "isin", "currency", "initial_amount", "maximum_amount", "ranking"],
        words: &[
            (r"^.Issuer. means", 9),
            (r"ISIN", 2),
            (r"nominal amount of (the|all) (initial )?bonds", 6),
            (r"subsequent bonds.{0,80}exceed", 6),
            (r"constitutes? direct", 9),
            (r"(SEK|EUR|NOK) ?\d{2,3}[,. ]\d{3}[,. ]\d{3}", 2),
        ],
        not: None,
    },
    Subject {
        name: "interest",
        keys: &["issue_date", "maturity", "base_rate", "margin"],
        words: &[
            (r"^.(First )?Issue Date. means", 9),
            (r"^.(Final )?(Maturity|Redemption) Date. means", 9),
            (r"^.Interest Rate. means", 9),
            (r"^.Base Rate. means", 7),
            (r"^.[a-z ]*Margin. means", 9),
            (r"\d per cent\. per annum", 3),
        ],
        not: None,
    },
    Subject {
        name: "redemption",
        keys: &["first_call", "call_price", "equity_claw"],
        words: &[
            (r"^.First Call Date. means", 9),
            (r"^.Call Option Amount. means", 9),
            (r"issuer may redeem all", 7),
            (r"on or after the first call date|including,? the first call date", 6),
            (r"(repay|redeem) up to", 7),
            (r"equity claw|equity listing event|public offering", 5),
            (r"per cent\. of the (outstanding )?nominal amount", 2),
        ],
        not: None,
    },
    Subject {
        name: "control",
        keys: &["put_price", "control_threshold"],
        words: &[
            (r"^.Change of Control( Event)?. means", 9),
            (r"right to request", 7),
            (r"repurchased? at a price|price per bond", 4),
            (r"change of control", 2),
        ],
        not: None,
    },
    Subject {
        name: "maintenance",
        keys: &["maintenance_leverage", "maintenance_cover", "maintenance_equity", "maintenance_cash"],
        words: &[
            (r"maintenance (test|covenants?) is met", 9),
            (r"maintenance (test|covenants?)", 4),
            (r"\d[.,]\d\d?( ?: ?1|x)", 4),
            (r"equity ratio|interest cover|leverage ratio|liquidity", 3),
            (r"at all times|each reference date", 1),
        ],
        not: Some(r"incurrence test (is|shall be) (met|satisfied)"),
    },
    Subject {
        name: "incurrence",
        keys: &["incurrence_leverage", "distribution_leverage", "incurrence_cover", "incurrence_equity"],
        words: &[
            (r"incurrence test. means|incurrence test is met if", 9),
            (r"\d[.,]\d\d?( ?: ?1|x)", 4),
            (r"equity ratio|interest cover|leverage|net debt", 3),
            (r"incurrence test", 2),
        ],
        not: Some(r"maintenance (test|covenants?) (is|are|shall be) (met|satisfied)"),
    },
    Subject {
        name: "earnings",
        keys: &["exceptional_cap", "leases"],
        words: &[
            (r"^.[a-z ]*EBITDA. means", 9),
            (r"^.[a-z ]*Net (Interest.Bearing )?Debt. means", 9),
            (r"^.(Finance|Operating|Capital) Leases?. means", 9),
            (r"exceptional items. means", 5),
            (r"^.Accounting Principles. means", 5),
            (r"IFRS 16|operating lease|office space", 3),
        ],
        not: None,
    },
    Subject {
        name: "limits",
        keys: &["distribution_cap", "general_basket", "cross_default"],
        words: &[
            (r"per cent\. of .{0,60}net (profit|income|result)", 9),
            (
                r"not (otherwise )?(permitted|covered) (by|under|pursuant)|in addition to the (exemptions|exceptions)",
                8,
            ),
            (r"any other financial indebtedness|general basket", 5),
            (r"cross.{0,3}(default|acceleration|payment)", 7),
            (r"financial indebtedness.{0,250}less than (SEK|EUR|NOK)", 7),
            (r"^.Permitted (Debt|Financial Indebtedness). means", 2),
        ],
        not: None,
    },
    Subject {
        name: "reports",
        keys: &["annual_report", "quarterly_report"],
        words: &[
            (r"(end|expiry) of (each|every) financial year", 9),
            (r"(end|expiry) of (each|every)( relevant)? (quarter|interim period)", 9),
            (r"audited consolidated financial statements|interim", 2),
        ],
        not: None,
    },
];

/// The longest text of excerpts in one form, in bytes. About 2,200 tokens.
const ROOM: usize = 8000;
/// The longest passage.
const PASSAGE: usize = 2400;

/// One question to the model.
#[derive(Debug, Clone, Serialize)]
pub struct Form {
    pub name: &'static str,
    pub keys: &'static [&'static str],
    pub system: &'static str,
    pub user: String,
}

pub fn forms(document: &Document) -> Vec<Form> {
    let passages = passages(document);
    SUBJECTS
        .iter()
        .map(|subject| {
            let words: Vec<(Regex, u32)> = subject
                .words
                .iter()
                .map(|(text, weight)| (pattern(&format!("(?ims){text}")), *weight))
                .collect();
            let other = subject.not.map(|words| pattern(&format!("(?i){words}")));
            let score = |part: &Range<usize>| -> u32 {
                let text = &document.text[part.clone()];
                if other.as_ref().is_some_and(|other| other.is_match(text))
                    && !text.to_lowercase().contains(subject.name)
                {
                    return 0;
                }
                words.iter().filter(|(word, _)| word.is_match(text)).map(|(_, weight)| weight).sum()
            };
            let mut best: Vec<_> =
                passages.iter().map(|part| (score(part), part)).filter(|(score, _)| *score > 0).collect();
            best.sort_by_key(|(score, part)| (std::cmp::Reverse(*score), part.start));
            let mut room = ROOM;
            best.retain(|(_, part)| {
                let fits = part.len() <= room;
                room -= if fits { part.len() } else { 0 };
                fits
            });
            best.sort_by_key(|(_, part)| part.start);
            let mut user = String::from("Excerpts:\n");
            for (_, part) in best {
                // A straight quotation mark in a quote breaks the JSON of a small model.
                let text = document.text[part.clone()].replace('"', "'");
                user += &format!("\n[page {}]\n{}\n", document.page(part.start), text.trim());
            }
            user += "\nQuestions:\n";
            for key in subject.keys {
                user += &format!("{key}: {}\n", terms::find(key).expect("every key is a term").question);
            }
            let entries: Vec<_> = subject
                .keys
                .iter()
                .map(|key| format!(r#""{key}": {{"quote": "...", "value": "..."}}"#))
                .collect();
            user += &format!("\nReply in this form:\n{{{}}}\n", entries.join(", "));
            Form { name: subject.name, keys: subject.keys, system: TASK, user }
        })
        .collect()
}

/// The document in pieces: one for each definition and clause, and long ones in parts.
fn passages(document: &Document) -> Vec<Range<usize>> {
    static START: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"^(["“”„]\s*[A-ZÅÄÖ0-9]|\d{1,2}(\.\d{1,2}){0,2}\.?\s+[A-ZÅÄÖ])"#).expect("valid")
    });
    // A point of a list, such as "(a)".
    static POINT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\([a-z]{1,2}\)\s").expect("valid"));
    let mut parts: Vec<Range<usize>> = Vec::new();
    let mut point = 0;
    for (start, _, row) in document.lines() {
        let end = start + row.len();
        match parts.last_mut() {
            Some(part) if !START.is_match(row) => {
                if POINT.is_match(row) {
                    point = start;
                }
                if end - part.start <= PASSAGE {
                    part.end = end;
                } else {
                    // Long lists are cut between two points.
                    let cut = if point > part.start && point < start { point } else { start };
                    part.end = part.end.min(cut);
                    parts.push(cut..end);
                }
            }
            _ => parts.push(start..end),
        }
    }
    parts
}

/// What came out of one answer.
#[derive(Debug, Default)]
pub struct Answers {
    pub readings: Readings,
    /// Terms with an answer that can't be used, and why.
    pub dropped: BTreeMap<&'static str, String>,
}

/// Reads the reply to a form. `issued` is needed if the model gives a date as a time after the first issue date.
pub fn read(document: &Document, form: &Form, reply: &str, issued: Option<Date>) -> Answers {
    let mut answers = Answers::default();
    let start = reply.find('{').unwrap_or(0);
    let end = reply.rfind('}').map_or(reply.len(), |end| end + 1);
    let json: serde_json::Value =
        serde_json::from_str(reply.get(start..end).unwrap_or("")).unwrap_or_default();
    let missing = if json.is_null() { "the reply is not JSON" } else { "no answer" };
    let mut issued = issued;
    for &key in form.keys {
        let term = terms::find(key).expect("every key is a term");
        let text = |name: &str| match &json[key] {
            // A small model sometimes gives the words alone, which then have to hold the value.
            serde_json::Value::String(words) => words.clone(),
            entry => match &entry[name] {
                serde_json::Value::String(text) => text.clone(),
                serde_json::Value::Number(number) => number.to_string(),
                _ => String::new(),
            },
        };
        if !json[key].is_object() && !json[key].is_string() {
            answers.dropped.insert(key, missing.into());
            continue;
        }
        let (value, quote) = (text("value"), text("quote"));
        let Some(normal) = term.kind.normal(&value, issued) else {
            answers.dropped.insert(key, format!("“{value}” is not a value of this kind"));
            continue;
        };
        if normal == NONE {
            answers.readings.insert(key, Reading { value: normal, part: None });
            continue;
        }
        let Some(part) = find(document, &quote) else {
            answers
                .dropped
                .insert(key, format!("“{value}”, with words that are not in the document: “{quote}”"));
            continue;
        };
        if key == "issue_date" {
            issued = Date::read(&normal.replace('-', " ")).or(issued);
        }
        answers.readings.insert(key, Reading { value: normal, part: Some(part) });
    }
    answers
}

/// The place of a quote, or of its longest part if the model left words out with "...". Gaps, quotation marks, points
/// and the case of the letters may differ.
pub fn find(document: &Document, quote: &str) -> Option<Range<usize>> {
    let mut parts: Vec<&str> = quote.split("...").flat_map(|part| part.split('…')).collect();
    parts.sort_by_key(|part| std::cmp::Reverse(part.len()));
    parts.into_iter().find_map(|part| {
        let words: Vec<String> = part
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .take(60)
            .map(regex::escape)
            .collect();
        if words.is_empty() {
            return None;
        }
        let words = Regex::new(&format!(r"(?i)\b{}\b", words.join(r"[^\p{L}\p{N}]+"))).ok()?;
        words.find(&document.text).map(|found| found.range())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Document {
        Document::plain(include_str!("../examples/bond/terms.txt"))
    }

    #[test]
    fn every_term_is_asked_once() {
        let mut keys: Vec<_> = SUBJECTS.iter().flat_map(|subject| subject.keys).collect();
        keys.sort();
        let mut all: Vec<_> = terms::TERMS.iter().map(|term| &term.key).collect();
        all.sort();
        assert_eq!(keys, all);
    }

    #[test]
    fn a_form_holds_the_passages_about_its_subject() {
        let forms = forms(&example());
        let form = |name| &forms.iter().find(|form| form.name == name).unwrap().user;
        assert!(form("maintenance").contains("5.00:1 from but excluding 31 December 2026"));
        assert!(form("earnings").contains("“Finance Lease” means"));
        assert!(form("reports").contains("four (4) months after the end"));
    }

    #[test]
    fn an_answer_needs_words_from_the_document() {
        let document = example();
        let form = forms(&document).into_iter().find(|form| form.name == "control").unwrap();
        let reply = r#"```json
            {"put_price": {"quote": "at a price per Bond equal to 101 per cent of the nominal amount", "value": "101 per cent."},
             "control_threshold": {"quote": "more than thirty (30) per cent. of the votes", "value": "30"}}
            ```"#;
        let answers = read(&document, &form, reply, None);
        assert_eq!(answers.readings["put_price"].value, "101");
        assert!(
            document
                .quote(answers.readings["put_price"].part.as_ref().unwrap())
                .starts_with("at a price per Bond")
        );
        assert!(answers.dropped["control_threshold"].contains("not in the document"));
    }
}
