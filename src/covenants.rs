//! Runs the covenants of a bond on the numbers of a company.

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::engine::{self, Figures, Headroom, Measure, Worked};
use crate::formula::{Effect, Formula, Item};
use crate::terms::{Date, level_on};

/// The numbers of a company, as kept in `figures/`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Company {
    pub name: String,
    /// The bond whose covenants are run, a file in `bonds/`.
    pub bond: String,
    pub currency: String,
    /// Where the words of the bond can be read in two ways, the way that a person chose.
    #[serde(default)]
    pub decisions: BTreeMap<Item, Decision>,
    pub periods: Vec<Period>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Decision {
    pub effect: Effect,
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Period {
    /// The last of the twelve months, such as `2025-09-30`.
    pub day: String,
    /// The report with the numbers, and its pages.
    pub source: String,
    pub pages: Vec<usize>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub note: Option<String>,
    /// Net debt / EBITDA as the company reports it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reported: Option<f64>,
    /// Interest cover as the company reports it.
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub reported_cover: Option<f64>,
    #[serde(flatten)]
    pub figures: Figures,
}

/// A covenant on one day.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Outcome {
    /// The term with the level, such as `incurrence_leverage`.
    pub key: &'static str,
    pub measure: Measure,
    pub level: f64,
    /// `None` if a number is missing.
    pub headroom: Option<Headroom>,
}

/// The calculation for one way to read the words.
#[derive(Debug, Clone, Serialize)]
pub struct Way {
    pub earnings: Worked,
    pub net_debt: Worked,
    pub leverage: Option<f64>,
    pub outcomes: Vec<Outcome>,
}

const TESTS: [(&str, Measure); 6] = [
    ("maintenance_leverage", Measure::Leverage),
    ("maintenance_cover", Measure::InterestCover),
    ("maintenance_cash", Measure::Cash),
    ("incurrence_leverage", Measure::Leverage),
    ("distribution_leverage", Measure::Leverage),
    ("incurrence_cover", Measure::InterestCover),
];

/// Runs all covenants, once for each way in which the formulas can be read. The first way takes the words literally.
pub fn run(
    earnings: &Formula,
    net_debt: &Formula,
    terms: &BTreeMap<String, String>,
    figures: &Figures,
    day: &str,
) -> Result<Vec<Way>> {
    let day = Date::read(day).with_context(|| format!("{day} is not a day"))?;
    let issued = terms.get("issue_date").and_then(|date| Date::read(date));
    // Without a number to start with there is no result. Other numbers count as zero.
    let start = figures.get(&Item::Ebitda).or(figures.get(&Item::Profit));
    let mut ways = Vec::new();
    for earnings in earnings.ways() {
        let (earnings, net_debt) = (engine::run(&earnings, figures), engine::run(net_debt, figures));
        let outcomes = TESTS
            .into_iter()
            .filter_map(|(key, measure)| Some((key, measure, level_on(terms.get(key)?, issued, day)?)))
            .map(|(key, measure, level)| {
                let figure = |item: Item| figures.get(&item).copied();
                let other = match measure {
                    Measure::Leverage => start.and(figure(Item::Debt)).map(|_| net_debt.total),
                    Measure::InterestCover => start.and(figure(Item::NetFinanceCosts)),
                    Measure::Cash => figure(Item::Cash),
                };
                let headroom = other.map(|other| engine::headroom(measure, level, earnings.total, other));
                Outcome { key, measure, level, headroom }
            })
            .collect();
        let debt = figures.contains_key(&Item::Debt);
        let leverage = (earnings.total > 0.0 && debt).then(|| net_debt.total / earnings.total);
        ways.push(Way { earnings, net_debt, leverage, outcomes });
    }
    Ok(ways)
}

impl Company {
    /// The formula with the decisions of a person.
    pub fn decide(&self, formula: &Formula) -> Formula {
        formula.decided(&self.decisions.iter().map(|(&item, decision)| (item, decision.effect)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definitions::Definitions;
    use crate::document::Document;
    use crate::{formula, rules};

    #[test]
    fn the_example_is_run_in_both_ways() {
        let document = Document::plain(include_str!("../examples/bond/terms.txt"));
        let definitions = Definitions::read(&document);
        let terms = rules::read(&document, &definitions)
            .into_iter()
            .map(|(key, r)| (key.to_owned(), r.value))
            .collect();
        let earnings = formula::earnings(&document, &definitions, None).unwrap();
        let net_debt = formula::net_debt(&document, &definitions, None).unwrap();
        let figures: Figures = [
            (Item::Ebitda, 130.0),
            (Item::LeaseCosts, 40.0),
            (Item::ExceptionalItems, 5.0),
            (Item::NetFinanceCosts, 45.0),
            (Item::Debt, 460.0),
            (Item::Leases, 200.0),
            (Item::Cash, 40.0),
        ]
        .into();
        let ways = run(&earnings, &net_debt, &terms, &figures, "2027-06-30").unwrap();
        // The cost of the leases stays in EBITDA, or is taken off it.
        assert_eq!(ways.iter().map(|way| way.earnings.total).collect::<Vec<_>>(), [135.0, 95.0]);
        assert_eq!(ways[0].net_debt.total, 420.0, "the leases are not debt");
        let met = |way: &Way| {
            way.outcomes.iter().map(|o| (o.key, o.level, o.headroom.unwrap().met)).collect::<Vec<_>>()
        };
        let expected = |incurrence| {
            [
                ("maintenance_leverage", 5.0, true),
                ("maintenance_cash", 50.0, false),
                ("incurrence_leverage", 3.5, incurrence),
                ("incurrence_cover", 2.0, true),
            ]
        };
        assert_eq!(met(&ways[0]), expected(true));
        assert_eq!(met(&ways[1]), expected(false));
        // Terms that a person corrected also change the formulas.
        let checked =
            [("leases", "debt"), ("exceptional_cap", "1")].map(|(k, v)| (k.into(), v.into())).into();
        let debt = net_debt.corrected(&checked);
        let way = &run(&earnings.corrected(&checked), &debt, &terms, &figures, "2027-06-30").unwrap()[0];
        assert_eq!((way.earnings.total.round(), way.net_debt.total), (131.0, 620.0));
        // A missing number is said, and not taken for zero.
        let way = &run(&earnings, &net_debt, &terms, &[(Item::Debt, 10.0)].into(), "2027-06-30").unwrap()[0];
        assert!(way.outcomes.iter().all(|outcome| outcome.headroom.is_none()) && way.leverage.is_none());
        assert_eq!(earnings.decided(&[(Item::LeaseCosts, Effect::Deduct)].into()).ways().len(), 1);
    }
}
