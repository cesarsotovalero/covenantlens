//! Runs formulas on reported numbers, and compares the result with the levels of a covenant.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::formula::{Effect, Formula, Item};

/// What a company reported for twelve months or for the last day of them, in millions. Costs, debts and cash are
/// positive.
pub type Figures = BTreeMap<Item, f64>;

/// One step of a calculation.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    pub item: Item,
    pub effect: Effect,
    /// `None` if there is no such number. It then counts as zero.
    pub reported: Option<f64>,
    /// The item is already in the EBITDA that the company reports.
    pub included: bool,
    /// What the step adds to the result.
    pub counted: f64,
    /// The most that the definition lets count.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Worked {
    pub total: f64,
    pub lines: Vec<Line>,
}

pub fn run(formula: &Formula, figures: &Figures) -> Worked {
    let ebitda = figures.get(&Item::Ebitda).copied();
    let mut lines: Vec<Line> = formula
        .steps
        .iter()
        .map(|step| {
            // Companies report EBITDA, and seldom all the numbers that lead to it.
            let included =
                ebitda.is_some() && matches!(step.item, Item::Tax | Item::FinanceCosts | Item::Depreciation);
            let reported = match step.item {
                Item::Profit if ebitda.is_some() => ebitda,
                _ if included => None,
                item => figures.get(&item).copied(),
            };
            let amount = reported.unwrap_or(0.0);
            let counted = match step.effect {
                Effect::Start | Effect::Add => amount,
                Effect::Deduct => -amount,
                Effect::Leave => 0.0,
            };
            Line { item: step.item, effect: step.effect, reported, included, counted, limit: None }
        })
        .collect();
    // "Not more than 10 per cent of EBITDA" limits a part of EBITDA by EBITDA itself. The limits are found by going
    // round until nothing moves. The shares of all limits together are far below 100 %, so this settles.
    let free: f64 =
        lines.iter().zip(&formula.steps).filter(|(_, s)| s.cap.is_none()).map(|(l, _)| l.counted).sum();
    let mut total = free;
    for _ in 0..100 {
        let mut next = free;
        for (line, step) in lines.iter_mut().zip(&formula.steps) {
            let Some(cap) = step.cap else { continue };
            let share = cap.share.map(|share| share * if cap.before { free } else { total });
            let limit = match (share, cap.amount) {
                (Some(share), Some(amount)) if cap.higher => share.max(amount),
                (Some(share), Some(amount)) => share.min(amount),
                (share, amount) => share.or(amount).unwrap_or(f64::INFINITY),
            }
            .max(0.0);
            line.limit = Some(limit);
            line.counted = line.reported.unwrap_or(0.0).min(limit);
            next += line.counted;
        }
        let settled = (next - total).abs() < 1e-9;
        total = next;
        if settled {
            break;
        }
    }
    Worked { total, lines }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// Net debt divided by EBITDA. It has to stay below the level.
    Leverage,
    /// EBITDA divided by net finance costs. It has to stay above the level.
    InterestCover,
    /// Cash. It has to stay above the level, in millions.
    Cash,
}

/// How far a company is from a level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Headroom {
    /// `None` if EBITDA is not positive, because the ratio then has no meaning. For cash, the cash itself.
    pub ratio: Option<f64>,
    pub level: f64,
    pub met: bool,
    /// The share of EBITDA that can be lost before the level is reached. Negative if it has been passed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub earnings: Option<f64>,
    /// New debt that fits under the level, in millions. Only for leverage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub debt: Option<f64>,
}

/// `other` is net debt for leverage, net finance costs for interest cover, and cash for cash.
pub fn headroom(measure: Measure, level: f64, ebitda: f64, other: f64) -> Headroom {
    // The EBITDA at which the ratio is exactly at the level.
    let needed = match measure {
        Measure::Leverage => other / level,
        Measure::InterestCover => other * level,
        Measure::Cash => {
            return Headroom { ratio: Some(other), level, met: other >= level, earnings: None, debt: None };
        }
    };
    let ratio = match measure {
        Measure::Leverage => (ebitda > 0.0).then(|| other / ebitda),
        _ => (other > 0.0).then(|| ebitda / other),
    };
    // More cash than debt meets a leverage test, whatever EBITDA is.
    let met = match measure {
        Measure::Leverage if other <= 0.0 => true,
        Measure::Leverage => ebitda > 0.0 && ebitda >= needed,
        _ => ebitda >= needed,
    };
    Headroom {
        ratio,
        level,
        met,
        earnings: (ebitda > 0.0).then(|| 1.0 - needed.max(0.0) / ebitda),
        debt: (measure == Measure::Leverage).then_some(level * ebitda - other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formula::{Cap, Step};

    fn formula(cap: Cap) -> Formula {
        let step = |item, effect, cap| Step {
            item,
            effect,
            cap,
            or: None,
            page: 1,
            quote: String::new(),
            part: 0..0,
        };
        let steps = vec![
            step(Item::Profit, Effect::Start, None),
            step(Item::Tax, Effect::Add, None),
            step(Item::ExceptionalItems, Effect::Add, Some(cap)),
            step(Item::LeaseCosts, Effect::Deduct, None),
        ];
        Formula { term: "EBITDA".into(), steps }
    }

    fn figures(exceptional: f64) -> Figures {
        [
            (Item::Profit, 80.0),
            (Item::Tax, 30.0),
            (Item::LeaseCosts, 10.0),
            (Item::ExceptionalItems, exceptional),
        ]
        .into()
    }

    #[test]
    fn a_limit_before_the_item_is_a_plain_share() {
        let worked = run(&formula(Cap { share: Some(0.1), before: true, ..Cap::default() }), &figures(50.0));
        assert!((worked.total - 110.0).abs() < 1e-6, "{worked:?}");
    }

    #[test]
    fn a_limit_on_the_result_includes_the_item_itself() {
        // 10 % of the result of which it is a part: x = 0.1 (100 + x)
        let worked = run(&formula(Cap { share: Some(0.1), ..Cap::default() }), &figures(50.0));
        assert!((worked.total - 100.0 / 0.9).abs() < 1e-6, "{worked:?}");
        assert!(
            (run(&formula(Cap { share: Some(0.1), ..Cap::default() }), &figures(5.0)).total - 105.0).abs()
                < 1e-6
        );
    }

    #[test]
    fn a_loss_leaves_no_room_for_items_with_a_limit() {
        let mut figures = figures(50.0);
        figures.insert(Item::Profit, -200.0);
        let worked = run(&formula(Cap { share: Some(0.1), before: true, ..Cap::default() }), &figures);
        assert!((worked.total + 180.0).abs() < 1e-6, "{worked:?}");
    }

    #[test]
    fn headroom_in_earnings_and_debt() {
        let h = headroom(Measure::Leverage, 4.0, 100.0, 300.0);
        assert_eq!((h.ratio, h.met, h.earnings, h.debt), (Some(3.0), true, Some(0.25), Some(100.0)));
        assert!(!headroom(Measure::Leverage, 2.5, 100.0, 300.0).met);
        assert!(!headroom(Measure::Leverage, 4.0, -10.0, 300.0).met);
        assert!(headroom(Measure::Leverage, 4.0, -10.0, -5.0).met);
        let h = headroom(Measure::InterestCover, 2.0, 100.0, 40.0);
        assert_eq!((h.ratio, h.met), (Some(2.5), true));
        assert!((h.earnings.unwrap() - 0.2).abs() < 1e-9);
    }

    #[test]
    fn reported_ebitda_holds_tax_already() {
        let formula = formula(Cap { amount: Some(5.0), ..Cap::default() });
        let figures = [(Item::Ebitda, 110.0), (Item::Tax, 30.0), (Item::LeaseCosts, 10.0)].into();
        let worked = run(&formula, &figures);
        assert_eq!(worked.total, 100.0);
        assert!(worked.lines[1].included);
    }
}
