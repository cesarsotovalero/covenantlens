//! A document as one text, in which every part knows its page and its place there.

use std::ops::Range;
use std::sync::LazyLock;

use anyhow::{Result, ensure};
use regex::Regex;
use serde::Serialize;

use crate::pdf::{self, Page, Row};

/// A regular expression in which a space stands for any gap, also the end of a row, and ` ?` for a gap or none.
pub fn pattern(text: &str) -> Regex {
    Regex::new(&text.replace(" ?", r"\s*").replace(' ', r"\s+"))
        .expect("the patterns of the program are valid")
}

#[derive(Debug, Default)]
pub struct Document {
    pub text: String,
    /// Where each row starts in the text.
    starts: Vec<usize>,
    rows: Vec<Row>,
    /// Width and height of each page.
    pub pages: Vec<(f32, f32)>,
}

/// A place on a page, in points from the top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Mark {
    pub page: usize,
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Document {
    pub fn read(data: &[u8]) -> Result<Self> {
        let pages = pdf::read(data)?;
        let sizes = pages.iter().map(|p| (p.width, p.height)).collect();
        let document = Self::from_rows(body(pages), sizes);
        ensure!(
            document.text.len() > 200,
            "the PDF file has no text. It may be a scan, and CovenantLens can't read pictures of text"
        );
        Ok(document)
    }

    /// A document without pages, for tests.
    pub fn plain(text: &str) -> Self {
        let row = |line: &str| {
            let text = line.split_whitespace().collect::<Vec<_>>().join(" ");
            let edges = (0..=text.chars().count()).map(|i| i as f32).collect();
            Row { page: 1, text, y: 0.0, size: 10.0, edges }
        };
        Self::from_rows(text.lines().map(row).filter(|r| !r.text.is_empty()).collect(), vec![(0.0, 0.0)])
    }

    fn from_rows(rows: Vec<Row>, pages: Vec<(f32, f32)>) -> Self {
        let mut document = Self { pages, ..Self::default() };
        for row in rows {
            document.starts.push(document.text.len());
            document.text.push_str(&row.text);
            document.text.push('\n');
            document.rows.push(row);
        }
        document
    }

    fn row_at(&self, position: usize) -> usize {
        self.starts.partition_point(|&start| start <= position).saturating_sub(1)
    }

    pub fn page(&self, position: usize) -> usize {
        self.rows.get(self.row_at(position)).map_or(1, |row| row.page)
    }

    /// Each row with its start in the text and its left edge on the page.
    pub fn lines(&self) -> impl Iterator<Item = (usize, f32, &str)> {
        self.starts.iter().zip(&self.rows).map(|(&start, row)| (start, row.edges[0], row.text.as_str()))
    }

    /// The words of a part of the text, without the breaks between rows.
    pub fn quote(&self, part: &Range<usize>) -> String {
        self.text[part.clone()].split_whitespace().collect::<Vec<_>>().join(" ")
    }

    /// The same for a person: without a stray bracket at the start, and cut after 300 letters.
    pub fn short_quote(&self, part: &Range<usize>) -> String {
        let quote = self.quote(part).trim_start_matches([')', ',', ';', ' ']).to_owned();
        match quote.char_indices().nth(300) {
            Some((end, _)) => format!("{} …", quote[..end].trim_end()),
            None => quote,
        }
    }

    /// One mark for each row that the part touches.
    pub fn marks(&self, part: &Range<usize>) -> Vec<Mark> {
        let mut marks = Vec::new();
        for index in self.row_at(part.start)..self.rows.len() {
            let (start, row) = (self.starts[index], &self.rows[index]);
            if start >= part.end {
                break;
            }
            let letter = |position: usize| {
                let within = position.saturating_sub(start).min(row.text.len());
                row.text[..within].chars().count()
            };
            let (from, to) = (letter(part.start), letter(part.end));
            if from < to {
                marks.push(Mark {
                    page: row.page,
                    left: row.edges[from],
                    right: row.edges[to],
                    top: row.y - 0.85 * row.size,
                    bottom: row.y + 0.3 * row.size,
                });
            }
        }
        marks
    }
}

/// All rows but the numbers of the pages, the stamps of signing services, and what stands on top or at the bottom
/// of many pages.
fn body(pages: Vec<Page>) -> Vec<Row> {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)^(page )?[-–]?\s*\d{1,3}\s*[-–]?(\s*(\(\d+\)|/\s*\d+|of \d+))?$").expect("valid")
    });
    static STAMP: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)docusign envelope|scrive|signicat").expect("valid"));
    let edge = |page: &Page, row: &Row| row.y < 0.09 * page.height || row.y > 0.9 * page.height;
    let shape = |row: &Row| row.text.replace(|c: char| c.is_ascii_digit(), "0");
    let mut seen = std::collections::HashMap::new();
    for page in &pages {
        for row in page.rows.iter().filter(|row| edge(page, row)) {
            *seen.entry(shape(row)).or_insert(0) += 1;
        }
    }
    let often = (pages.len() / 4).max(3);
    let keep = |page: &Page, row: &Row| {
        let repeated = edge(page, row) && seen.get(&shape(row)).is_some_and(|&times| times > often);
        !(repeated || edge(page, row) && NUMBER.is_match(&row.text) || STAMP.is_match(&row.text))
    };
    let mut rows = Vec::new();
    for page in pages {
        rows.extend(page.rows.iter().filter(|row| keep(&page, row)).cloned());
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_knows_its_rows() {
        let document = Document::plain("The ratio of Net\nDebt to EBITDA\nis less than 3.50:1.");
        let found = pattern("Net Debt to EBITDA").find(&document.text).unwrap().range();
        assert_eq!(document.quote(&found), "Net Debt to EBITDA");
        let marks = document.marks(&found);
        assert_eq!(marks.iter().map(|m| (m.left, m.right)).collect::<Vec<_>>(), [(13.0, 16.0), (0.0, 14.0)]);
    }
}
