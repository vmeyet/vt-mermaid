//! A task's score: the text written for it, and the number JavaScript's `Number` makes of it, as mermaid's db calls it.

use crate::source::is_space;

/// A task's score, any number or none: mermaid's scale runs from 0 to 5, and its db refuses nothing.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::journey) struct Score {
    /// As written, without the spaces around it.
    pub(in crate::journey) written: String,
    /// [`f64::NAN`] for a text that is no number.
    pub(in crate::journey) value: f64,
}

impl Score {
    pub(super) fn read(text: &str) -> Self {
        let written = text.trim_matches(is_space);
        Self { written: written.to_owned(), value: number(written).unwrap_or(f64::NAN) }
    }
}

/// JavaScript's `Number` on a text without spaces around it: nothing is 0, and `0x`, `0o` and `0b` open whole numbers.
fn number(text: &str) -> Option<f64> {
    if text.is_empty() {
        return Some(0.0);
    }
    match text.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => return whole(&text[2..], 16),
        Some("0o") => return whole(&text[2..], 8),
        Some("0b") => return whole(&text[2..], 2),
        _ => {}
    }
    let unsigned = text.strip_prefix(['+', '-']).unwrap_or(text);
    let decimal = unsigned.starts_with(|char: char| char.is_ascii_digit() || char == '.');
    (decimal || unsigned == "Infinity").then(|| text.parse().ok()).flatten()
}

fn whole(digits: &str, radix: u32) -> Option<f64> {
    let digits: Option<Vec<u32>> = digits.chars().map(|char| char.to_digit(radix)).collect();
    let digits = digits.filter(|digits| !digits.is_empty())?;
    Some(digits.iter().fold(0.0, |value, &digit| value * f64::from(radix) + f64::from(digit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values<const N: usize>(texts: [&str; N]) -> [f64; N] {
        texts.map(|text| Score::read(text).value)
    }

    #[test]
    fn a_number_is_read_as_javascript_reads_it() {
        assert_eq!(values([" 5 ", "-2", "+3", "3.5", ".5", "5.", "1e2"]), [5.0, -2.0, 3.0, 3.5, 0.5, 5.0, 100.0]);
        assert_eq!(values(["0x1F", "0O17", "0b101"]), [31.0, 15.0, 5.0]);
        assert_eq!(values(["Infinity", "-Infinity"]), [f64::INFINITY, f64::NEG_INFINITY]);
    }

    #[test]
    fn a_score_left_out_is_zero() {
        assert_eq!(values(["", "  \t"]), [0.0, 0.0]);
    }

    #[test]
    fn a_text_that_is_no_number_has_no_value() {
        let texts = ["Me", "5 stars", "1_000", "infinity", "inf", "nan", "NaN", "-0x1", "0x", "0b2", "e5", ".", "-", "--1", "1,5", "é"];

        assert!(values(texts).iter().all(|value| value.is_nan()), "{:?}", values(texts));
    }

    #[test]
    fn a_score_keeps_the_text_written_for_it() {
        assert_eq!(Score::read(" great ").written, "great");
    }
}
