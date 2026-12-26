//! The text of a PDF file, row by row, with the place of each letter on the page.

use anyhow::{Result, anyhow, ensure};
use hayro::hayro_interpret::font::GlyphRun;
use hayro::hayro_interpret::hayro_cmap::BfString;
use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_interpret::{
    BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps, InterpreterCache,
    InterpreterSettings, SoftMask, interpret_page,
};
use hayro::hayro_syntax::Pdf;
use hayro::kurbo::{BezPath, Point, Rect};

/// A row of text. Places are in points from the top left corner of the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Number of the page, from 1.
    pub page: usize,
    pub text: String,
    /// The baseline.
    pub y: f32,
    pub size: f32,
    /// The left edge of each letter of the text, and the right edge of the last one.
    pub edges: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub rows: Vec<Row>,
}

struct Letter {
    text: String,
    left: f32,
    right: f32,
    y: f32,
    size: f32,
}

#[derive(Default)]
struct Letters(Vec<Letter>);

impl Device<'_> for Letters {
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, '_>, props: DrawProps<'_>, _: &DrawMode) {
        for glyph in run.glyphs() {
            let place = props.transform * glyph.transform();
            let [a, b, _, d, ..] = place.as_coeffs();
            if b.abs() > a.abs() {
                continue; // text along the edge of the page
            }
            let width = match &**glyph {
                hayro::hayro_interpret::font::Glyph::Outline(g) => g.advance_width(),
                hayro::hayro_interpret::font::Glyph::Type3(g) => g.advance_width(),
            };
            let start = place * Point::ZERO;
            let end = place * Point::new(f64::from(width.unwrap_or(500.0)), 0.0);
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(text)) => text,
                // Many fonts without a table of letters keep the usual order, where the space is number 3.
                None => match glyph.char_code() {
                    code @ 3..=97 => char::from(code as u8 + 29).to_string(),
                    _ => char::REPLACEMENT_CHARACTER.to_string(),
                },
            };
            self.0.push(Letter {
                text,
                left: start.x as f32,
                right: end.x as f32,
                y: start.y as f32,
                size: (d.abs() * 1000.0) as f32,
            });
        }
    }
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'_>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'_>>, _: BlendMode, _: bool, _: bool) {}
    fn draw_image(&mut self, _: Image<'_, '_>, _: ImageDrawProps<'_>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

pub fn read(data: &[u8]) -> Result<Vec<Page>> {
    let pdf = open(data)?;
    ensure!(!pdf.pages().is_empty(), "the PDF file has no pages");
    let cache = InterpreterCache::new();
    let mut pages = Vec::new();
    for (number, page) in pdf.pages().iter().enumerate() {
        let (width, height) = page.render_dimensions();
        let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
        let start = page.initial_transform(true).to_kurbo();
        let mut context = Context::new(start, area, &cache, pdf.xref(), InterpreterSettings::default());
        let mut letters = Letters::default();
        interpret_page(page, &mut context, &mut letters);
        pages.push(Page { width, height, rows: rows(number + 1, letters.0) });
    }
    Ok(pages)
}

pub fn open(data: &[u8]) -> Result<Pdf> {
    Pdf::new(data.to_vec()).map_err(|e| anyhow!("this is not a PDF file that can be read: {e:?}"))
}

/// Letters on about the same height belong to one row. Files often leave out spaces, so wide gaps become one.
fn rows(page: usize, mut letters: Vec<Letter>) -> Vec<Row> {
    letters.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut lines: Vec<Vec<Letter>> = Vec::new();
    for letter in letters {
        match lines.last_mut() {
            Some(line) if letter.y - line[line.len() - 1].y < 0.35 * letter.size.max(4.0) => {
                line.push(letter)
            }
            _ => lines.push(vec![letter]),
        }
    }
    lines.into_iter().filter_map(|line| row(page, line)).collect()
}

fn row(page: usize, mut line: Vec<Letter>) -> Option<Row> {
    line.sort_by(|a, b| a.left.total_cmp(&b.left));
    let size = line.iter().map(|l| l.size).fold(0.0, f32::max);
    let y = line.iter().max_by(|a, b| a.size.total_cmp(&b.size))?.y;
    let mut text = String::new();
    let mut edges = Vec::new();
    let mut right = f32::MIN;
    for letter in &line {
        let blank = letter.text.chars().all(|c| c.is_whitespace() || c == '\u{a0}');
        if (blank || letter.left - right > 0.18 * size) && !text.is_empty() && !text.ends_with(' ') {
            text.push(' ');
            edges.push(right);
        }
        if !blank {
            for c in letter.text.chars().filter(|c| !c.is_control() && *c != '\u{ad}') {
                text.push(c);
                edges.push(letter.left);
            }
        }
        right = letter.right;
    }
    while text.ends_with(' ') {
        text.pop();
        edges.pop();
    }
    let last = line.iter().filter(|l| !l.text.trim().is_empty()).map(|l| l.right).fold(0.0, f32::max);
    edges.push(last);
    (!text.is_empty()).then_some(Row { page, text, y, size, edges })
}
