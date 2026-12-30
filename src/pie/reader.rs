//! Reads a pie chart back from the rows of its drawing alone, for the tests: each slice's label, its bar's length, its
//! percentage and its value.

use vt_canvas::text_width;

/// A bar's glyphs by the eighths of a column they fill, from one.
const EIGHTHS: [char; 8] = ['▏', '▎', '▍', '▌', '▋', '▊', '▉', '█'];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Slice {
    /// Without its blanks, as a line may end inside a word.
    pub(super) label: String,
    /// Its bar's length in eighths of a column.
    pub(super) eighths: usize,
    pub(super) percent: String,
    /// The value in brackets after the percentage, none when there is none.
    pub(super) value: Option<String>,
}

/// The slices `rows` draw, a chart's without its title: one on each row ending in its figures, a row without any going on
/// with the label over it.
pub(super) fn read(rows: &[String]) -> Vec<Slice> {
    let mut slices: Vec<Slice> = Vec::new();
    for row in rows {
        match Slice::read(row) {
            Some(slice) => slices.push(slice),
            None => slices.last_mut().unwrap().label += &unspaced(row),
        }
    }
    slices
}

impl Slice {
    fn read(row: &str) -> Option<Self> {
        let row = row.trim_end();
        let (figures, value) = match row.strip_suffix(']').and_then(|row| row.rsplit_once("  [")) {
            Some((figures, value)) => (figures, Some(value.to_owned())),
            None => (row, None),
        };
        let (before, percent) = figures.rsplit_once(' ').filter(|(_, percent)| is_percent(percent))?;
        let label = before.trim_end().trim_end_matches(EIGHTHS);
        let bar = before.trim_end()[label.len()..].chars();
        let eighths = bar.map(|glyph| EIGHTHS.iter().position(|&eighth| eighth == glyph).unwrap() + 1).sum();
        Some(Self { label: unspaced(label), eighths, percent: percent.to_owned(), value })
    }
}

fn is_percent(text: &str) -> bool {
    let number = text.trim_start_matches(['<', '>']).strip_suffix('%');
    number.is_some_and(|number| number.contains('.') && number.parse::<f64>().is_ok())
}

/// Where the bars of `rows` start, the same column for all, none when no slice has one.
pub(super) fn bars_x(rows: &[String]) -> Option<usize> {
    let starts: Vec<usize> = rows.iter().filter_map(|row| row.find(EIGHTHS).map(|at| text_width(&row[..at]))).collect();
    assert!(starts.windows(2).all(|pair| pair[0] == pair[1]), "bars start in columns {starts:?}");
    starts.first().copied()
}

pub(super) fn unspaced(text: &str) -> String {
    text.split_whitespace().collect()
}
