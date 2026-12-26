//! What the web page calls. Everything travels as JSON, but the picture of a page.

use std::collections::BTreeMap;

use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings};
use serde::Serialize;
use serde_json::json;
use wasm_bindgen::prelude::*;

use crate::compare::{Record, found};
use crate::definitions::Definitions;
use crate::document::Document;
use crate::formula::Formula;
use crate::terms::{self, Date};
use crate::{covenants, model, pdf};

fn error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

fn text(value: impl Serialize) -> Result<String, JsError> {
    serde_json::to_string(&value).map_err(error)
}

/// A PDF file that the person opened. It stays in the browser.
#[wasm_bindgen]
pub struct Bond {
    file: hayro::hayro_syntax::Pdf,
    document: Document,
    forms: Vec<model::Form>,
}

#[wasm_bindgen]
impl Bond {
    #[wasm_bindgen(constructor)]
    pub fn new(data: Vec<u8>) -> Result<Bond, JsError> {
        let document = Document::read(&data).map_err(error)?;
        let forms = model::forms(&document);
        Ok(Self { file: pdf::open(&data).map_err(error)?, document, forms })
    }

    /// What the rules find.
    pub fn record(&self) -> Result<String, JsError> {
        let definitions = Definitions::read(&self.document);
        let record = Record::read(&self.document, &definitions, true);
        text(json!({ "record": record, "definitions": definitions.all.len(), "pages": self.document.pages }))
    }

    /// The questions for the model.
    pub fn forms(&self) -> Result<String, JsError> {
        text(&self.forms)
    }

    /// Reads the reply of the model to one form.
    pub fn answer(&self, form: usize, reply: &str, issued: Option<String>) -> Result<String, JsError> {
        let form = self.forms.get(form).ok_or_else(|| JsError::new("there is no such form"))?;
        let answers = model::read(&self.document, form, reply, issued.as_deref().and_then(Date::read));
        text(json!({ "model": found(&self.document, &answers.readings, true), "dropped": answers.dropped }))
    }

    /// A page as a picture, four bytes for each dot.
    pub fn page(&self, number: usize, width: u16) -> Result<Vec<u8>, JsError> {
        let page = self
            .file
            .pages()
            .get(number.wrapping_sub(1))
            .ok_or_else(|| JsError::new("there is no such page"))?;
        // The renderer cuts the width to a whole number, so aim at the middle.
        let scale = (f32::from(width) + 0.5) / page.render_dimensions().0;
        let size = PixmapSettings { x_scale: scale, y_scale: scale, bg_color: WHITE };
        let (cache, reading) = (RenderCache::new(), InterpreterSettings::default());
        let picture = hayro::render(page, &cache, &reading, &RenderSettings::default(), &size);
        Ok(picture.data_as_u8_slice().to_vec())
    }
}

/// Runs the covenants. The formulas are as in a record, the terms are values under their keys, and the figures are
/// numbers under the names of the items.
#[wasm_bindgen]
pub fn run(earnings: &str, net_debt: &str, terms: &str, figures: &str, day: &str) -> Result<String, JsError> {
    let earnings: Formula = serde_json::from_str(earnings).map_err(error)?;
    let net_debt: Formula = serde_json::from_str(net_debt).map_err(error)?;
    let terms: BTreeMap<String, String> = serde_json::from_str(terms).map_err(error)?;
    let figures = serde_json::from_str(figures).map_err(error)?;
    text(covenants::run(&earnings, &net_debt, &terms, &figures, day).map_err(error)?)
}

/// What a person typed for a term, in the way that values are written. Nothing if it is no such value.
#[wasm_bindgen]
pub fn normal(key: &str, value: &str, issued: Option<String>) -> Option<String> {
    terms::find(key)?.kind.normal(value, issued.as_deref().and_then(Date::read))
}

/// A formula that fits the terms that a person has checked.
#[wasm_bindgen]
pub fn corrected(formula: &str, terms: &str) -> Result<String, JsError> {
    let formula: Formula = serde_json::from_str(formula).map_err(error)?;
    text(formula.corrected(&serde_json::from_str(terms).map_err(error)?))
}
