//! User journeys: the tasks of each section one per row, with their score on a scale of marks, then their actors.

mod diagram;
mod draw;
mod layout;
mod marks;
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

/// Draws `prepared` in the first fit no wider than the settings allow; a journey without a title, a section or a task is
/// an empty canvas.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?;
    let layout = first_fitting(Fit::ALL.into_iter().map(|fit| Layout::new(&diagram, fit, settings)), settings.max_width)?;
    draw::draw(&layout, diagram.title.as_deref(), settings)
}

/// How much a journey holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Tasks read, at most [`MAX_TASKS`](crate::MAX_TASKS).
    pub tasks: usize,
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|journey| Counts { tasks: journey.tasks.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::{GlyphSet, text_width};

    use super::reader::{self, Section, unspaced};
    use super::*;
    use crate::Role;
    use crate::error::{MAX_CELLS, MAX_SOURCE_BYTES, MAX_TASKS, MAX_WIDTH};
    use crate::settings::LongWords;
    use crate::source::{self, listed};

    /// A score of each sort, texts of wide characters, an actor without a name, and sections empty, unnamed and named alike.
    const UNUSUAL: &str = "journey\n before: 4: Ann\n section Scores\n zero: 0: Ann\n below: -2: Ann\n over: 7: Ann\n half: 3.5: Ann\n between: 3.7: Ann\n \
                           text: great: Ann\n left out:: Ann\n nobody: 3\n trailing: 3: Ann,\n twice: 3: Ann, Ann\n section  \n unnamed: 2: Bo\n \
                           section 日本語\n お茶を入れる: 5: 猫, 犬\n a<br/>b: 2: x<br>y\n section Empty\n section Scores\n again: 1: Ann";

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    /// The rows of `body` without the blanks ending them.
    fn drawn(body: &str, max_width: u16) -> Vec<String> {
        rows(&format!("journey\n{body}"), max_width).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_40_and_80_columns() {
        for (name, source) in listed("tests/journey/diagrams.txt") {
            for width in [40, 80] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let canvas = render("journey\n title A day\n section Work\n Make tea: 5: Me\n Do work: 9: Me, Cat\n Rest: 0", 80).unwrap();

        insta::assert_snapshot!(canvas.lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn unusual_scores_actors_and_sections_match_their_snapshot() {
        insta::assert_snapshot!(rows(UNUSUAL, 80).join("\n"));
    }

    /// What `source` says, as [`reader`] reads it back.
    fn written(source: &str) -> Vec<Section> {
        let prepared = source::prepare(source);
        let mut scores = parse::read(&prepared, parse::Limits::DRAWN).unwrap().tasks.into_iter().map(|task| said(&task.score));
        let mut task = |task: &diagram::Task| reader::Task {
            name: unspaced(&task.name.replace("<br/>", " ")),
            score: scores.next().unwrap(),
            actors: unspaced(&actors(task).join(", ").replace("<br>", " ")),
        };
        let section = |section: &diagram::Section| Section {
            name: section.name.as_deref().map(unspaced).unwrap_or_default(),
            tasks: section.tasks.iter().map(&mut task).collect(),
        };
        Diagram::read(&prepared).unwrap().sections.iter().map(section).collect()
    }

    fn actors(task: &diagram::Task) -> Vec<&str> {
        task.actors.iter().map(|actor| actor.text.as_str()).collect()
    }

    /// A whole score on the scale as its number, any other as written.
    fn said(score: &parse::Score) -> String {
        let whole = !score.written.is_empty() && (0..=5).any(|step| f64::from(step).total_cmp(&score.value).is_eq());
        if whole { score.value.to_string() } else { unspaced(&score.written) }
    }

    /// `source` read back from its drawing, the title and the row under it left out.
    fn read_back(source: &str, width: u16) -> Vec<Section> {
        let sections = written(source);
        let rows = rows(source, width);
        assert!(rows.iter().all(|row| text_width(row) <= usize::from(width)), "{rows:#?}");
        let titled = Diagram::read(&source::prepare(source)).unwrap().title.is_some();
        let body = if titled { rows.iter().position(|row| row.trim().is_empty()).map_or(rows.len(), |blank| blank + 1) } else { 0 };
        reader::read(&rows[body..], sections.iter().any(|section| !section.name.is_empty()))
    }

    #[test]
    fn corpus_diagrams_read_back_with_every_task_whole_under_its_section() {
        for (name, source) in listed("corpus/journey") {
            for width in [30, 40, 60, 80, 120] {
                assert_eq!(read_back(&source, width), written(&source), "{name} at {width}: {:#?}", rows(&source, width));
            }
        }
    }

    #[test]
    fn a_reader_tells_each_task_s_section_score_and_actors_at_any_width() {
        for source in [UNUSUAL, include_str!("../../tests/journey/first-renewal.mmd"), "journey\n a b c d: 5: Me, You\n e: 2: You"] {
            for width in 23..=100 {
                assert_eq!(read_back(source, width), written(source), "at {width}: {:#?}", rows(source, width));
            }
        }
    }

    #[test]
    fn a_task_is_a_row_with_its_score_and_actors_under_column_heads() {
        assert_eq!(
            drawn("section Work\n Make tea: 5: Me\n Do work: 1: Me, Cat\nsection Home\n Sit: 3", 80),
            ["Work        Score  Actors", "  Make tea  ●●●●●  Me", "  Do work   ●○○○○  Me, Cat", "", "Home", "  Sit       ●●●○○",]
        );
    }

    #[test]
    fn a_journey_without_sections_or_actors_has_neither_an_indent_nor_an_actors_head() {
        assert_eq!(drawn("Make tea: 5\nSit: 0", 80), ["          Score", "Make tea  ●●●●●", "Sit       ○○○○○"]);
    }

    #[test]
    fn a_score_over_the_scale_fills_it_with_a_plus_and_its_number_whatever_its_size() {
        assert_eq!(drawn("a: 5\nb: 5.2\nc: 1e300", 80)[1..], ["a  ●●●●●", "b  ●●●●●+ 5.2", "c  ●●●●●+ 1e300"]);
    }

    #[test]
    fn a_score_that_is_no_number_is_its_text_alone_and_one_left_out_is_blank_unlike_a_zero() {
        assert_eq!(drawn("a: great: Me\nb:: Me\nc: 0: Me", 80), ["   Score  Actors", "a  great  Me", "b         Me", "c  ○○○○○  Me"]);
        assert_eq!(drawn("section S\n a long name:: Me", 13), ["S", "  a long name", "      Me"]);
    }

    #[test]
    fn a_score_under_the_scale_reaches_no_step_and_one_between_two_halves_keeps_its_number() {
        assert_eq!(
            drawn("a: 0\nb: -2\nc: 3.5\nd: 3.7\ne: 5.5", 80)[1..],
            ["a  ○○○○○", "b  ○○○○○ -2", "c  ●●●◐○", "d  ●●●◐○ 3.7", "e  ●●●●●+ 5.5"]
        );
    }

    #[test]
    fn names_and_actors_wrap_side_by_side_a_line_ending_between_two_actors() {
        assert_eq!(
            drawn("Ask for a demo of the features: 3: Visitor, Sales engineer, Account manager", 50),
            [
                "                   Score  Actors",
                "Ask for a demo of  ●●●○○  Visitor, Sales engineer,",
                "  the features            Account manager",
            ]
        );
    }

    #[test]
    fn a_name_goes_over_its_score_where_the_columns_are_too_narrow() {
        assert_eq!(
            drawn("section Work\n Import the data of the tool: 1: Administrator, Support engineer", 32),
            ["Work", "  Import the data of the tool", "    ●○○○○  Administrator,", "           Support engineer"]
        );
    }

    #[test]
    fn a_long_word_is_broken_or_cut_as_the_settings_say_once_no_line_holds_it() {
        let source = "journey\n a: 5: Supercalifragilisticexpialidocious";
        let cut = render_with(&source::prepare(source), Settings::new(26).long_words(LongWords::Cut)).unwrap();

        assert_eq!(rows(source, 26)[1], "  ●●●●●  Supercalifragilis");
        assert_eq!(cut.lines(GlyphSet::Unicode).nth(1).unwrap(), "  ●●●●●  Supercalifragili⋯");
    }

    #[test]
    fn a_journey_too_wide_is_refused_with_a_width_it_fits() {
        for source in [UNUSUAL, include_str!("../../tests/journey/first-renewal.mmd")] {
            for max_width in 1..18 {
                let Err(Error::TooWide { width, .. }) = render(source, max_width) else { panic!("drawn in {max_width} columns") };

                assert!(render(source, u16::try_from(width).unwrap()).is_ok(), "{width} at {max_width}");
            }
        }
    }

    #[test]
    fn a_statement_s_title_is_drawn_before_the_front_matter_s() {
        let front_matter = "---\ntitle: Front\n---\njourney\n a: 5\n";

        assert_eq!(rows(front_matter, 80)[0].trim(), "Front");
        assert_eq!(rows(&format!("{front_matter} title Own<br>title"), 80)[..2], ["   Own    ", "  title   "]);
    }

    #[test]
    fn markup_and_quotes_are_drawn_as_written_and_entities_decoded() {
        assert_eq!(drawn("<b>a</b> #amp; \"b\": 5: **Me**", 80)[1], "<b>a</b> & \"b\"  ●●●●●  **Me**");
    }

    #[test]
    fn a_section_s_name_and_an_actor_take_their_numbers_texts_the_label_role_and_scales_the_node_role() {
        let canvas = render("journey\n section S\n a: 1: Me", 80).unwrap();
        let roles = |row: usize| -> Vec<(String, Role)> {
            let runs = canvas.rows(GlyphSet::Unicode).nth(row).unwrap();
            runs.into_iter().filter(|run| !run.text.trim().is_empty()).map(|run| (run.text, run.role.role)).collect()
        };

        assert_eq!(roles(0)[0], ("S".to_owned(), Role::Series(0)));
        assert_eq!(roles(1).iter().map(|(_, role)| *role).collect::<Vec<_>>(), [Role::Label, Role::Node, Role::Series(1)]);
    }

    #[test]
    fn a_journey_with_nothing_after_its_header_is_an_empty_canvas() {
        assert_eq!(rows("journey", 80), [""; 0]);
    }

    #[test]
    fn a_journey_at_the_task_limit_is_drawn() {
        let source = format!("journey\n{}", " task: 5: Me\n".repeat(MAX_TASKS));

        assert_eq!(rows(&source, 80).len(), MAX_TASKS + 1);
    }

    /// Nothing but the source's length bounds them.
    #[test]
    fn as_many_sections_and_actors_as_the_source_holds_are_drawn() {
        let sections = format!("journey\n{}", "section a\n".repeat(MAX_SOURCE_BYTES / 10 - 1));
        let actors = format!("journey\na:5:{}", "b,".repeat(MAX_SOURCE_BYTES / 2 - 6));

        assert_eq!(rows(&sections, 80).len(), 2 * (MAX_SOURCE_BYTES / 10 - 1) - 1);
        assert!(render(&actors, 80).is_ok());
    }

    #[test]
    fn a_drawing_over_the_canvas_cells_is_too_large() {
        let source = format!("journey\n a{}: 5: {}", "<br>".repeat(15_000), "x ".repeat(40));

        assert!(matches!(render(&source, MAX_WIDTH), Err(Error::TooLarge { max_cells: MAX_CELLS, .. })));
    }
}
