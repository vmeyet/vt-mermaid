//! What a pie chart draws: its title, then each slice's label, its bar's length, its percentage and its value, as texts.

use super::parse::{self, Limits, Pie};
use crate::Role;
use crate::error::Error;
use crate::source::{Prepared, entity};

/// Colours mermaid's themes have for slices, `pie1` to `pie12`.
const COLOURS: u8 = 12;

/// A pie chart as it is drawn, its labels still to wrap. Mermaid draws them as SVG text, which shows markup as written.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Diagram {
    pub(super) title: Option<String>,
    /// In the order written, which is the one mermaid draws and colours them in.
    pub(super) slices: Vec<Slice>,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Slice {
    pub(super) label: String,
    /// Its value on a scale where the largest slice's is 1.
    pub(super) length: f64,
    /// Its part of all the slices together.
    pub(super) percent: String,
    /// Its value in brackets, when the source asks for it.
    pub(super) value: Option<String>,
    pub(super) role: Role,
}

impl Diagram {
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let pie = parse::read(prepared, Limits::DRAWN)?;
        Ok(Self { title: prepared.drawn_title(pie.title.as_deref()), slices: slices(&pie) })
    }
}

fn slices(pie: &Pie) -> Vec<Slice> {
    let lengths = lengths(pie);
    let total: f64 = lengths.iter().sum();
    pie.slices
        .iter()
        .zip(&lengths)
        .enumerate()
        .map(|(index, (slice, &length))| Slice {
            label: entity::decoded(&slice.label),
            length,
            percent: percent(if total > 0.0 { length / total } else { 0.0 }),
            value: pie.show_data.then(|| format!("[{}]", number(slice.value))),
            role: Role::series(index, COLOURS),
        })
        .collect()
}

/// Each value over the largest, all 0 when that is 0: their sum is finite even where the values' own is not.
fn lengths(pie: &Pie) -> Vec<f64> {
    let values = || pie.slices.iter().map(|slice| slice.value.min(f64::MAX));
    let largest = values().fold(0.0, f64::max);
    values().map(|value| if largest > 0.0 { value / largest } else { 0.0 }).collect()
}

/// `share`, from 0 to 1, as a percentage to a tenth, which says neither 0 of a slice above it nor 100 of one with others.
fn percent(share: f64) -> String {
    let tenths = (share * 1000.0).round();
    if share > 0.0 && tenths < 1.0 {
        return "<0.1%".to_owned();
    }
    if share < 1.0 && tenths > 999.0 {
        return ">99.9%".to_owned();
    }
    format!("{:.1}%", tenths / 10.0)
}

/// `value` as JavaScript writes a number, which mermaid shows: an exponent only from 1e21 and under 1e-6.
fn number(value: f64) -> String {
    if value.is_infinite() {
        "Infinity".to_owned()
    } else if value >= 1e21 {
        format!("{value:e}").replace('e', "e+")
    } else if value > 0.0 && value < 1e-6 {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn percents(values: &str) -> Vec<String> {
        let slices: String = values.split(' ').enumerate().map(|(index, value)| format!("\"{index}\": {value}\n")).collect();
        read(&format!("pie\n{slices}")).slices.into_iter().map(|slice| slice.percent).collect()
    }

    #[test]
    fn a_percentage_is_a_slice_s_part_of_the_sum_to_the_nearest_tenth_a_half_going_up() {
        assert_eq!(percents("386 85 15"), ["79.4%", "17.5%", "3.1%"]);
        assert_eq!(percents("1 15"), ["6.3%", "93.8%"]);
    }

    #[test]
    fn a_slice_under_a_tenth_of_a_percent_is_told_apart_from_a_zero_and_one_with_others_from_the_whole() {
        assert_eq!(percents("9999 1 0"), [">99.9%", "<0.1%", "0.0%"]);
        assert_eq!(percents("5 0"), ["100.0%", "0.0%"]);
    }

    #[test]
    fn slices_all_zero_have_no_length_and_no_percentage_but_zero() {
        let slices = read("pie\n\"a\": 0\n\"b\": 0").slices;

        assert!(slices.iter().all(|slice| slice.length == 0.0 && slice.percent == "0.0%"), "{slices:?}");
    }

    #[test]
    fn values_whose_sum_is_past_the_largest_number_or_past_it_themselves_still_share_the_pie() {
        let huge = "9".repeat(308);

        assert_eq!(percents(&format!("{huge} {huge}")), ["50.0%", "50.0%"]);
        assert_eq!(percents(&format!("{huge}99 1")), ["100.0%", "<0.1%"]);
    }

    #[test]
    fn a_value_is_shown_only_with_show_data_and_as_javascript_writes_it() {
        let source = "\"a\": 42.960\n\"b\": 5.0\n\"c\": -0\n\"d\": 1250000";
        let values = |header: &str| -> Vec<Option<String>> {
            read(&format!("{header}\n{source}")).slices.into_iter().map(|slice| slice.value).collect()
        };

        assert_eq!(values("pie showData"), ["[42.96]", "[5]", "[0]", "[1250000]"].map(|value| Some(value.to_owned())));
        assert_eq!(values("pie"), [None, None, None, None]);
        assert_eq!(
            [123456789012345680000.0, 1e21, 1.5e300, 0.000001, 0.00000015, f64::INFINITY].map(number),
            ["123456789012345680000", "1e+21", "1.5e+300", "0.000001", "1.5e-7", "Infinity"]
        );
    }

    #[test]
    fn slices_are_numbered_in_the_order_written_zeros_included_and_start_over_after_12() {
        let source = format!("pie\n{}", (0..14).map(|index| format!("\"{index}\": {}\n", index % 2)).collect::<String>());
        let numbers = (0..12).chain(0..2).map(Role::Series);

        assert_eq!(read(&source).slices.iter().map(|slice| slice.role).collect::<Vec<_>>(), numbers.collect::<Vec<_>>());
    }

    #[test]
    fn a_statement_s_title_is_kept_before_the_front_matter_s_unless_it_is_empty() {
        let titled = |statement: &str| read(&format!("---\ntitle: Front\n---\npie {statement}\n")).title;

        assert_eq!((titled("title Own"), titled("title")), (Some("Own".to_owned()), Some("Front".to_owned())));
    }
}
