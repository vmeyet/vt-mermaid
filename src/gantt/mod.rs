//! Gantt charts: each task's bar on a time axis, its name in a gutter beside it, or over it when that is too wide.

mod axis;
mod diagram;
mod draw;
mod layout;
mod parse;
mod time;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::{Error, first_fitting};
use crate::settings::Settings;
use crate::source::Prepared;
use diagram::Diagram;
use layout::Form;

/// Placements tried: names in a gutter cut to half the width or to 30 columns, whichever is more, then to 16, then each
/// over its bar.
const FORMS: [Form; 3] = [Form::Gutter { cut: 30 }, Form::Gutter { cut: 16 }, Form::Stacked];

/// Draws `prepared` in the first form that fits.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?;
    let layout = first_fitting(FORMS.iter().map(|&form| layout::place(&diagram, form, settings.max_width)), settings.max_width)?;
    draw::draw(&layout, diagram.title.as_ref(), settings.max_width)
}

/// How much a gantt chart holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Tasks read, at most [`MAX_TASKS`](crate::MAX_TASKS).
    pub tasks: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|gantt| Counts { tasks: gantt.tasks.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::error::{MAX_CELLS, MAX_TASKS};
    use crate::source::{self, listed};

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_30_80_and_120_columns() {
        for (name, source) in listed("tests/gantt/diagrams.txt") {
            for width in [30, 80, 120] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let source = include_str!("../../tests/gantt/plan.mmd");

        insta::assert_snapshot!(render(source, 60).unwrap().lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn a_gantt_chart_too_narrow_for_a_gutter_names_each_task_over_its_bar() {
        insta::assert_snapshot!(rows(include_str!("../../tests/gantt/plan.mmd"), 20).join("\n"));
    }

    /// Mermaid draws a gantt chart's texts as SVG text, which shows tags and Markdown as written.
    #[test]
    fn emphasis_markup_is_drawn_as_written() {
        let source = "gantt\n  title <b>Bold</b> **title**\n  section `code`\n  <i>a</i> : 2014-01-01, 1d";

        insta::assert_snapshot!(rows(source, 50).join("\n"));
    }

    /// Every corpus gantt chart mermaid draws is drawn within the width, from 20 to 120 columns, with block glyphs every
    /// terminal font holds: none from Symbols for Legacy Computing.
    #[test]
    fn corpus_diagrams_are_drawn_within_the_width_in_common_glyphs() {
        for (name, source) in listed("corpus/gantt") {
            for width in [20, 30, 50, 80, 120] {
                let Ok(canvas) = render(&source, width) else { continue };
                let drawn: Vec<String> = canvas.lines(GlyphSet::Unicode).collect();
                let fits = |row: &String| vt_canvas::text_width(row) <= usize::from(width);
                let common = |row: &String| !row.chars().any(|char| ('\u{1FB00}'..='\u{1FBFF}').contains(&char));
                assert!(drawn.iter().all(|row| fits(row) && common(row)), "{name} at {width}: {drawn:#?}");
            }
        }
    }

    #[test]
    fn a_gantt_chart_without_tasks_is_an_empty_canvas() {
        assert_eq!(rows("gantt\n  dateFormat YYYY-MM-DD", 80), [""; 0]);
    }

    #[test]
    fn a_task_starts_in_the_column_of_its_date() {
        let source = "gantt\n  axisFormat %d\n  a : 2014-01-01, 10d\n  b : 2014-01-06, 5d";

        assert_eq!(rows(source, 22)[..2], ["a ████████████████████", "b           ██████████"]);
    }

    #[test]
    fn names_too_wide_for_the_gutter_are_cut_before_they_go_over_their_bars() {
        let source = "gantt\n  axisFormat %d\n  a task named at length : 2014-01-01, 2d";

        assert_eq!(rows(source, 28)[0], "a task named at⋯ ███████████");
        assert_eq!(rows(source, 26)[..2], ["a task named at length    ", "██████████████████████████"]);
    }

    #[test]
    fn a_long_name_stays_whole_while_the_bars_keep_half_the_width() {
        let source = "gantt\n  axisFormat %d\n  a task named at length past thirty : 2014-01-01, 2d";

        assert_eq!(rows(source, 69)[0], format!("a task named at length past thirty {}", "█".repeat(34)));
        assert_eq!(rows(source, 68)[0], format!("a task named at length past thir⋯ {}", "█".repeat(34)));
    }

    #[test]
    fn a_gantt_chart_narrower_than_every_form_is_refused_with_its_narrowest_width() {
        assert_eq!(render("gantt\n  a : 2014-01-01, 1d", 9).err(), Some(Error::TooWide { width: 10, max_width: 9 }));
    }

    #[test]
    fn a_milestone_is_a_diamond_in_the_middle_of_its_span_and_a_vert_a_dashed_line_named_under_the_axis() {
        let source = "gantt\n  axisFormat %d\n  a : 2014-01-01, 4d\n  m : milestone, 2014-01-03, 0d\n  v : vert, 2014-01-02, 0d";

        assert_eq!(rows(source, 12), ["a ██████████", "m   ╎  ⬥    ", "  ─────────┐", "          05", "    v       "]);
    }

    #[test]
    fn a_gantt_chart_at_the_task_limit_is_drawn() {
        let source = format!("gantt\n  first : 2014-01-01, 1d\n{}", "  next : 1d\n".repeat(MAX_TASKS - 1));

        assert_eq!(render(&source, 80).map(|canvas| canvas.height()), Ok(u16::try_from(MAX_TASKS).unwrap() + 2));
    }

    #[test]
    fn a_drawing_over_the_canvas_cells_is_too_large() {
        let source = format!("gantt\n  first : 2014-01-01, 1d\n{}", "  next : 1d\n".repeat(MAX_TASKS - 1));

        assert!(matches!(render(&source, 1_000), Err(Error::TooLarge { max_cells: MAX_CELLS, .. })));
    }
}
