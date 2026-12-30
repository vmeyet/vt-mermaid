//! Pie charts: a row per slice, its label, a bar on the scale of the largest slice, its percentage and, with `showData`,
//! its value.
//!
//! Every slice has its row, those mermaid leaves out of its pie included: it draws none under 1%, and names them in its
//! legend without a percentage.

mod diagram;
mod draw;
mod layout;
mod parse;
#[cfg(test)]
mod reader;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::{Error, first_fitting};
use crate::settings::Settings;
use crate::source::Prepared;
use diagram::Diagram;
use layout::{Fit, Layout};

/// Draws `prepared` in the first fit no wider than the settings allow; a pie chart without a title or a slice is an empty
/// canvas.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?;
    let layout = first_fitting(Fit::ALL.into_iter().map(|fit| Layout::new(&diagram, fit, settings)), settings.max_width)?;
    draw::draw(&layout, diagram.title.as_deref(), settings)
}

/// How much a pie chart holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Slices read, at most [`MAX_SLICES`](crate::MAX_SLICES).
    pub slices: usize,
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|pie| Counts { slices: pie.slices.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::{GlyphSet, text_width};

    use super::reader::{self, Slice, bars_x, unspaced};
    use super::*;
    use crate::Role;
    use crate::error::{MAX_CELLS, MAX_SLICES, MAX_WIDTH};
    use crate::settings::LongWords;
    use crate::source::{self, listed};

    const TICKETS: &str = include_str!("../../tests/pie/tickets.mmd");
    /// Values of each sort, and labels of wide characters, empty, in lines, written twice, and like a drawing's own parts.
    const UNUSUAL: &str = "pie showData\n \"zero\": 0\n \"minus zero\": -0\n \"tiny\": 0.00000001\n \"large\": 123456789012\n \"decimal\": \
                           1728394506.5\n \"\": 5\n \"日本語のとても長いラベル\": 9876543210\n \"two\nlines\": 1111111111\n 'a \"b\" 50%': 1\n \
                           \"large\": 7\n \"<b>c</b> #amp; d\": 3000000000\n \"averyveryverylongwordwithoutaspace\": 2";

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    /// The rows of `body` without the blanks ending them.
    fn drawn(body: &str, max_width: u16) -> Vec<String> {
        rows(&format!("pie {body}"), max_width).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_40_60_and_80_columns() {
        for (name, source) in listed("tests/pie/diagrams.txt") {
            for width in [40, 60, 80] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        insta::assert_snapshot!(render(TICKETS, 60).unwrap().lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn unusual_labels_and_values_match_their_snapshot() {
        insta::assert_snapshot!(rows(UNUSUAL, 60).join("\n"));
    }

    /// `source` read back from its drawing, the title and the row under it left out.
    fn read_back(source: &str, width: u16) -> Vec<Slice> {
        let rows = rows(source, width);
        assert!(rows.iter().all(|row| text_width(row) <= usize::from(width)), "{rows:#?}");
        let titled = Diagram::read(&source::prepare(source)).unwrap().title.is_some();
        let body = if titled { rows.iter().position(|row| row.trim().is_empty()).map_or(rows.len(), |blank| blank + 1) } else { 0 };
        bars_x(&rows[body..]);
        reader::read(&rows[body..])
    }

    /// Checks that `source` drawn at `width` gives every slice back: its label, its percentage, its value if asked for, and a
    /// bar on one scale, at least an eighth long unless it is zero.
    fn assert_reads_back(source: &str, width: u16) {
        let pie = parse::parse(source, parse::Limits::DRAWN).unwrap();
        let read = read_back(source, width);
        let total: f64 = pie.slices.iter().map(|slice| slice.value).sum();
        let largest = pie.slices.iter().map(|slice| slice.value).fold(0.0, f64::max);
        let scale = read.iter().map(|slice| slice.eighths).max().unwrap_or(0);

        assert_eq!(read.len(), pie.slices.len(), "at {width}: {read:#?}");
        for (read, slice) in read.iter().zip(&pie.slices) {
            assert_eq!(read.label, unspaced(&source::entity::decoded(&slice.label)), "at {width}");
            assert_eq!(read.value.is_some(), pie.show_data);
            assert!(read.value.iter().all(|value| value.parse::<f64>().unwrap().total_cmp(&slice.value).is_eq()), "{read:?}");
            assert_eq!(read.eighths == 0, slice.value.total_cmp(&0.0).is_eq(), "{read:?}");
            if total > 0.0 {
                let percent: f64 = read.percent.trim_matches(['<', '>', '%']).parse().unwrap();
                assert!((percent - slice.value / total * 100.0).abs() <= 0.1, "{read:?} of {slice:?}");
                let length = slice.value / largest * f64::from(u32::try_from(scale).unwrap());
                assert!((f64::from(u32::try_from(read.eighths).unwrap()) - length).abs() <= 1.0, "{read:?} on {scale}");
            }
        }
    }

    #[test]
    fn corpus_diagrams_read_back_with_every_slice_whole() {
        let mut read = 0;
        for (_, source) in listed("corpus/pie") {
            if parse::parse(&source, parse::Limits::DRAWN).is_ok() {
                for width in [30, 40, 60, 80, 120] {
                    assert_reads_back(&source, width);
                }
                read += 1;
            }
        }

        assert_eq!(read, 63);
    }

    #[test]
    fn a_reader_tells_each_slice_s_label_bar_percentage_and_value_at_any_width() {
        for width in 40..=100 {
            assert_reads_back(UNUSUAL, width);
            assert_reads_back(TICKETS, width);
        }
    }

    #[test]
    fn a_slice_is_a_row_with_its_bar_and_percentage_under_the_title() {
        assert_eq!(
            drawn("title Pets adopted\n \"Dogs\" : 386\n \"Cats\" : 85\n \"Rats\" : 15", 80),
            [
                "          Pets adopted",
                "",
                "Dogs  ████████████████████  79.4%",
                "Cats  ████▍                 17.5%",
                "Rats  ▊                      3.1%"
            ]
        );
    }

    #[test]
    fn show_data_adds_each_value_in_brackets() {
        assert_eq!(
            drawn("showData\n \"Dogs\": 386\n \"Cats\": 85.50", 80),
            ["Dogs  ████████████████████  81.9%  [386]", "Cats  ████▍                 18.1%  [85.5]"]
        );
    }

    #[test]
    fn a_tiny_slice_keeps_a_sliver_a_zero_has_none_and_all_zeros_have_no_bar() {
        assert_eq!(
            drawn("\n \"a\": 9999\n \"b\": 1\n \"c\": 0", 30)[1..],
            ["b  ▏                     <0.1%", "c                         0.0%"]
        );
        assert_eq!(drawn("\n \"a\": 0\n \"b\": 0", 30), ["a                        0.0%", "b                        0.0%"]);
    }

    #[test]
    fn bars_shrink_then_labels_wrap_where_the_width_is_too_narrow() {
        let body = "\n \"Time spent looking for a movie\": 90\n \"Time spent watching it\": 10";

        assert_eq!(drawn(body, 50)[0], "Time spent looking for a movie  ███████████  90.0%");
        assert_eq!(
            drawn(body, 40),
            ["Time spent looking      █████████  90.0%", "  for a movie", "Time spent watching it  █          10.0%"]
        );
    }

    #[test]
    fn a_long_word_is_broken_or_cut_as_the_settings_say_once_no_line_holds_it() {
        let source = "pie\n \"Supercalifragilisticexpialidocious\": 1";
        let cut = render_with(&source::prepare(source), Settings::new(40).long_words(LongWords::Cut)).unwrap();

        assert_eq!(rows(source, 40).len(), 2);
        assert!(cut.lines(GlyphSet::Unicode).next().unwrap().contains('⋯'));
    }

    #[test]
    fn a_pie_chart_too_wide_is_refused_with_a_width_it_fits() {
        for source in [UNUSUAL, TICKETS, "pie\n \"a\": 1"] {
            for max_width in 1..14 {
                let Err(Error::TooWide { width, .. }) = render(source, max_width) else { panic!("drawn in {max_width} columns") };

                assert!(render(source, u16::try_from(width).unwrap()).is_ok(), "{width} at {max_width}");
            }
        }
    }

    #[test]
    fn each_bar_takes_the_series_of_its_slice_and_texts_the_label_role() {
        let canvas = render("pie showData\n \"a\": 2\n \"b\": 0\n \"c\": 1", 80).unwrap();
        let runs = canvas.rows(GlyphSet::Unicode).flatten().filter(|run| !run.text.trim().is_empty());
        let (bars, texts): (Vec<_>, Vec<_>) = runs.partition(|run| run.text.contains('█'));

        assert_eq!(bars.iter().map(|run| run.role.role).collect::<Vec<_>>(), [Role::Series(0), Role::Series(2)]);
        assert!(texts.iter().all(|run| run.role.role == Role::Label), "{texts:?}");
    }

    /// Mermaid draws a slice's label as SVG text, which shows tags and Markdown as written.
    #[test]
    fn emphasis_markup_is_drawn_as_written() {
        insta::assert_snapshot!(rows("pie title <b>Bold</b> **title**\n \"<i>a</i> **b**<br>`c`\": 1", 60).join("\n"));
    }

    #[test]
    fn a_pie_chart_without_slices_is_its_title_alone_or_an_empty_canvas() {
        assert_eq!(rows("pie title Pets", 80), ["Pets"]);
        assert_eq!(rows("pie showData", 80), [""; 0]);
    }

    #[test]
    fn a_pie_chart_at_the_slice_limit_is_drawn() {
        let source = format!("pie\n{}", (0..MAX_SLICES).map(|index| format!("\"{index}\": {index}\n")).collect::<String>());

        assert_eq!(rows(&source, 80).len(), MAX_SLICES);
    }

    #[test]
    fn a_drawing_over_the_canvas_cells_is_too_large() {
        let label = format!("{}{}", "x\n".repeat(15_000), "x ".repeat(40));

        assert!(matches!(render(&format!("pie\n\"{label}\": 1"), MAX_WIDTH), Err(Error::TooLarge { max_cells: MAX_CELLS, .. })));
    }
}
