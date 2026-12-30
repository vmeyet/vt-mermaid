//! Mermaid's pie db (`pieDb.ts`): which slices the statements make.

use std::collections::HashSet;

use super::{Invalid, Limits};
use crate::error::Error;

/// A pie chart as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(in crate::pie) struct Pie {
    /// The last `title`'s text, none when it is empty.
    pub(in crate::pie) title: Option<String>,
    /// Whether the header asks for the values (`showData`).
    pub(in crate::pie) show_data: bool,
    /// In the order written, a label written again left out with its value.
    pub(in crate::pie) slices: Vec<Slice>,
}

#[derive(Debug, Clone, PartialEq)]
pub(in crate::pie) struct Slice {
    pub(in crate::pie) label: String,
    /// Zero or more once in a [`Pie`], and infinite for a number too large to hold.
    pub(in crate::pie) value: f64,
}

/// What the grammar reads, every slice as written.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Statements {
    pub(super) title: Option<String>,
    pub(super) show_data: bool,
    pub(super) slices: Vec<Slice>,
}

/// The pie chart `statements` make, refused when a slice is negative or once it holds more slices than `limits` allow.
pub(super) fn apply(statements: Statements, limits: Limits) -> Result<Pie, Error> {
    let mut labels = HashSet::new();
    let mut slices = Vec::new();
    for Slice { label, value } in statements.slices {
        if value < 0.0 {
            return Err(Invalid::Negative { label, value }.into());
        }
        if !labels.insert(label.clone()) {
            continue;
        }
        if slices.len() == limits.slices {
            return Err(Error::TooManySlices { slices: limits.slices + 1 });
        }
        slices.push(Slice { label, value: value.abs() });
    }
    Ok(Pie { title: statements.title.filter(|title| !title.is_empty()), show_data: statements.show_data, slices })
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(body: &str) -> Pie {
        parse(&format!("pie\n{body}\n"), Limits::DRAWN).unwrap()
    }

    #[test]
    fn slices_keep_the_order_written_and_a_label_its_first_value() {
        let slices = read("\"b\": 1\n\"a\": 30\n\"b\": 9\n\"B\": 2").slices;

        assert_eq!(
            slices.iter().map(|slice| (slice.label.as_str(), slice.value)).collect::<Vec<_>>(),
            [("b", 1.0), ("a", 30.0), ("B", 2.0)]
        );
    }

    #[test]
    fn a_negative_slice_is_refused_even_under_a_label_written_before() {
        for source in ["pie\n \"a\": -60.67", "pie\n \"a\": 1\n \"a\": -60.67"] {
            assert_eq!(parse(source, Limits::DRAWN), Err(Error::Invalid { reason: "the slice \"a\" is negative: -60.67".to_owned() }));
        }
    }

    #[test]
    fn a_zero_is_kept_and_a_minus_zero_is_one() {
        assert!(read("\"a\": 0\n\"b\": -0").slices.iter().all(|slice| slice.value.total_cmp(&0.0).is_eq()));
    }

    #[test]
    fn an_empty_title_is_none() {
        assert_eq!((read("title a").title.as_deref(), read("title a\ntitle").title), (Some("a"), None));
    }

    #[test]
    fn labels_written_again_do_not_count_towards_the_limit() {
        let limits = Limits { slices: 1 };
        let source = "pie\n \"a\": 1\n \"a\": 2\n";

        assert!(parse(source, limits).is_ok());
        assert_eq!(parse(&format!("{source} \"b\": 1\n"), limits), Err(Error::TooManySlices { slices: 2 }));
    }
}
