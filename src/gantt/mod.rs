//! Gantt charts: each task's bar on a time axis, its name in a gutter beside it, or over it when that is too wide, and a
//! faint line up from each date behind them.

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

/// Placements tried: names in a gutter, wrapped to half the width or to 30 columns, whichever is more, then to 16, then
/// each over its bar.
const FORMS: [Form; 3] = [Form::Gutter { columns: 30 }, Form::Gutter { columns: 16 }, Form::Stacked];

/// Draws `prepared` in the first form that fits.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared, settings.max_steps)?;
    let layout = first_fitting(FORMS.iter().map(|&form| layout::place(&diagram, form, settings)), settings.max_width)?;
    draw::draw(&layout, diagram.title.as_deref(), settings)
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
    use crate::Role;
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
    fn walking_excluded_days_takes_its_steps_from_the_settings() {
        let prepared = source::prepare("gantt\n  excludes weekends\n  a : 2014-01-03, 3d\n");
        let drawn_within = |steps| render_with(&prepared, Settings::new(80).max_steps(steps)).map(|_| ());

        assert_eq!(drawn_within(5), Ok(()));
        assert_eq!(drawn_within(4), Err(Error::TooComplex));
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

        assert_eq!(rows(source, 22)[..2], ["a ████████████████████", "b         ┊ ██████████"]);
    }

    #[test]
    fn a_name_too_wide_for_the_gutter_wraps_beside_its_bar_which_stands_on_its_first_row() {
        let source = "gantt\n  axisFormat %d\n  a task named at length : 2014-01-01, 2d\n  b : 2d";

        assert_eq!(rows(source, 28)[..3], ["a task named at ██████┊    ┊", "length          ┊     ┊    ┊", "b               ┊     ██████"]);
    }

    #[test]
    fn a_long_name_stays_on_one_row_while_the_bars_keep_half_the_width() {
        let source = "gantt\n  axisFormat %d\n  a task named at length past thirty : 2014-01-01, 2d";

        assert_eq!(rows(source, 69)[0], format!("a task named at length past thirty {}", "█".repeat(34)));
        assert!(rows(source, 68)[1].starts_with("thirty "));
    }

    #[test]
    fn a_name_of_more_than_3_rows_beside_its_bar_goes_over_it() {
        let named = |words: usize| rows(&format!("gantt\n  {} : 2014-01-01, 2d", ["twelve-chars"; 7][..words].join(" ")), 40);

        assert_eq!(named(6)[..3].iter().map(|row| row[..25].trim()).collect::<Vec<_>>(), ["twelve-chars twelve-chars"; 3]);
        assert_eq!(named(7)[3], "█".repeat(40));
    }

    #[test]
    fn a_critical_task_is_named_in_bold() {
        let canvas = render("gantt\n  a : crit, 2014-01-01, 1d\n  b : 1d", 40).unwrap();

        let bold = |run: &vt_canvas::Run<Paint>| run.emphasis == vt_canvas::Emphasis::BOLD;
        let names: Vec<bool> = canvas.rows(GlyphSet::Unicode).take(2).map(|row| bold(&row[0])).collect();
        assert_eq!(names, [true, false]);
    }

    #[test]
    fn a_title_wider_than_the_drawing_wraps_in_its_middle_from_a_statement_or_the_front_matter() {
        let tasks = "  axisFormat %d\n  a : 2014-01-01, 2d";
        let statement = format!("gantt\n  title A title past its width\n{tasks}");
        let front_matter = format!("---\ntitle: A title past its width\n---\ngantt\n{tasks}");

        for source in [statement, front_matter] {
            assert_eq!(rows(&source, 18)[..4], [" A title past its ", "      width       ", "                  ", "a ████████████████"]);
        }
    }

    #[test]
    fn a_section_title_runs_over_the_columns_of_the_bars() {
        let source = "gantt\n  axisFormat %d\n  section   A long title<br>of two rows\n  a : 2014-01-01, 2d";

        assert_eq!(rows(source, 20)[..3], ["A long title┊      ┊", "of two rows ┊      ┊", "  a ████████████████"]);
    }

    #[test]
    fn a_start_missing_a_digit_is_drawn_centuries_away_on_an_axis_with_years() {
        let source = "gantt\n  axisFormat %m-%d\n  tickInterval 1week\n  a : 2024-12-01, 7d\n  b : 202-12-01, 7d";

        assert_eq!(
            rows(source, 40),
            [
                "a                 ┊                    ▕",
                "b ▏               ┊                    ┊",
                "  ────────────────┴────────────────────┘",
                "              1000-01-01      2000-01-01"
            ]
        );
    }

    #[test]
    fn the_names_of_vert_markers_share_a_row_where_they_fit() {
        let source = "gantt\n  axisFormat %d\n  a : 2014-01-01, 4d\n  end : vert, 2014-01-05, 0d\n  one : vert, 2014-01-01, 0d\n  two : vert, 2014-01-02, 0d";

        assert_eq!(rows(source, 18)[3..], [" one           end", "     two          "]);
    }

    #[test]
    fn a_gantt_chart_narrower_than_every_form_is_refused_with_its_narrowest_width() {
        assert_eq!(render("gantt\n  a : 2014-01-01, 1d", 9).err(), Some(Error::TooWide { width: 10, max_width: 9 }));
    }

    #[test]
    fn a_milestone_is_a_diamond_in_the_middle_of_its_span_and_a_vert_a_dashed_line_named_under_the_axis() {
        let source = "gantt\n  axisFormat %d\n  a : 2014-01-01, 4d\n  m : milestone, 2014-01-03, 0d\n  v : vert, 2014-01-02, 0d";

        assert_eq!(rows(source, 12), ["a ██████████", "m   ╎  ◆   ┊", "  ─────────┘", "          05", "    v       "]);
    }

    #[test]
    fn a_date_line_goes_up_from_each_tick_and_stops_at_bars_milestones_and_titles() {
        let source = "gantt\n  axisFormat %d\n  tickInterval 5day\n  section A title over the bars\n  a : 2014-01-01, 7d\n  \
                      b : milestone, 2014-01-11, 0d\n  section S\n  c : 2014-01-12, 9d";

        assert_eq!(
            rows(source, 44)[..6],
            [
                "A title over the bars   ┊         ┊        ┊",
                "  a ██████████████      ┊         ┊        ┊",
                "  b ┊         ┊         ◆         ┊        ┊",
                "S   ┊         ┊         ┊         ┊        ┊",
                "  c ┊         ┊         ┊ ██████████████████",
                "    └─────────┴─────────┴─────────┴────────┘"
            ]
        );
    }

    #[test]
    fn a_date_line_has_a_role_of_its_own_and_the_axis_keeps_the_edge_s() {
        let canvas = render("gantt\n  axisFormat %d\n  a : 2014-01-01, 4d\n  b : 4d", 40).unwrap();

        let runs: Vec<(String, Role)> = canvas.rows(GlyphSet::Unicode).flatten().map(|run| (run.text, run.role.role)).collect();
        assert!(runs.iter().all(|(text, role)| text.contains('┊') == (*role == Role::Grid)), "{runs:?}");
        assert!(runs.iter().any(|(text, role)| text.contains('┴') && *role == Role::Edge), "{runs:?}");
    }

    #[test]
    fn a_vert_marker_on_a_date_stands_in_place_of_its_line() {
        let source = "gantt\n  axisFormat %d\n  tickInterval 2day\n  a : 2014-01-01, 1d\n  b : 2014-01-01, 9d\n  v : vert, 2014-01-05, 0d";

        let rows = rows(source, 38);
        assert_eq!(rows[0], "a ████    ┊       ╎       ┊       ┊   ");
        assert_eq!(rows[2], "  └───────┴───────┴───────┴───────┴───");
    }

    #[test]
    fn dates_closer_than_5_columns_and_names_over_their_bars_have_no_lines() {
        let drawn = |width| rows("gantt\n  axisFormat %d\n  tickInterval 1day\n  a : 2014-01-01, 1d\n  b : 230h", width);
        let stacked = rows(include_str!("../../tests/gantt/plan.mmd"), 20);

        assert_eq!([56, 54].map(|width| drawn(width).concat().contains('┊')), [true, false]);
        assert!(drawn(54)[2].contains('┬'));
        assert!(!stacked.concat().contains('┊'));
    }

    #[test]
    fn a_gantt_chart_of_markers_alone_keeps_its_ticks() {
        let rows = rows("gantt\n  axisFormat %d\n  v : vert, 2014-01-01, 0d\n  w : vert, 2014-01-03, 0d", 20);

        assert!(rows[0].contains('┌'), "{rows:#?}");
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
