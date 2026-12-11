//! Timelines: periods side by side over their events, or one under the other when that is too wide or asked for.

mod diagram;
mod draw;
mod layout;
mod parse;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::Error;
use crate::settings::Settings;
use crate::source::Prepared;
use diagram::Diagram;
use layout::{Fit, Layout};
use parse::Direction;

/// A way to place a timeline's periods.
type Form = fn(&Diagram, Fit, u16) -> Result<Layout, Error>;

/// Draws `prepared` in the first form that fits: across with words kept whole, then down, then each again with words
/// fitted to their lines; a `TD` timeline is only drawn down.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?;
    let (loose, tight) = (Fit { long_words: settings.long_words, tight: false }, Fit { long_words: settings.long_words, tight: true });
    let tries: &[(Form, Fit)] = match diagram.direction {
        Direction::LeftRight => &[(layout::across, loose), (layout::down, loose), (layout::across, tight), (layout::down, tight)],
        Direction::TopDown => &[(layout::down, loose), (layout::down, tight)],
    };
    let mut narrowest = usize::MAX;
    for &(form, fit) in tries {
        match form(&diagram, fit, settings.max_width) {
            Ok(layout) => return draw::draw(&layout, diagram.title.as_ref(), settings.max_width),
            Err(Error::TooWide { width, .. }) => narrowest = narrowest.min(width),
            Err(error) => return Err(error),
        }
    }
    Err(Error::TooWide { width: narrowest, max_width: usize::from(settings.max_width) })
}

/// How much a timeline holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Sections, periods and events together, as [`MAX_EVENTS`](crate::MAX_EVENTS) counts them.
    pub events: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|timeline| Counts { events: timeline.events() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::error::{MAX_CELLS, MAX_EVENTS};
    use crate::settings::LongWords;
    use crate::source::{self, listed};

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_40_80_and_120_columns() {
        for (name, source) in listed("tests/timeline/diagrams.txt") {
            for width in [40, 80, 120] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let canvas = render("timeline\n  title Releases\n  section Early\n  2002 : LinkedIn\n  2004 : Facebook : Google", 40).unwrap();

        insta::assert_snapshot!(canvas.lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    /// Mermaid draws a timeline's texts as SVG text, which shows tags and Markdown as written.
    #[test]
    fn emphasis_markup_is_drawn_as_written() {
        let canvas = render("timeline\n  title <b>Bold</b> **title**\n  <i>2002</i> : `code` and _md_", 80).unwrap();

        insta::assert_snapshot!(canvas.lines(GlyphSet::Unicode).collect::<Vec<_>>().join("\n"));
    }

    /// Every corpus timeline is drawn within the width.
    #[test]
    fn corpus_diagrams_are_drawn_within_40_and_80_columns() {
        for (name, source) in listed("corpus/timeline") {
            for width in [40, 80] {
                let drawn = rows(&source, width);
                assert!(drawn.iter().all(|row| vt_canvas::text_width(row) <= usize::from(width)), "{name} at {width}: {drawn:#?}");
            }
        }
    }

    #[test]
    fn a_timeline_with_nothing_after_its_header_is_an_empty_canvas() {
        assert_eq!(rows("timeline", 80), [""; 0]);
    }

    #[test]
    fn a_td_timeline_is_drawn_down_however_wide() {
        assert_eq!(rows("timeline TD\n  2002 : LinkedIn", 120), ["2002 ─── LinkedIn"]);
    }

    #[test]
    fn a_timeline_too_wide_across_is_drawn_down() {
        let source = "timeline\n  2002 : LinkedIn\n  2004 : Facebook\n  2005 : YouTube";

        assert_eq!(
            rows(source, 24),
            ["2002 ─┬─ LinkedIn", "      │          ", "2004 ─┼─ Facebook", "      │          ", "2005 ─┴─ YouTube "]
        );
    }

    #[test]
    fn words_are_kept_whole_down_before_they_are_broken_across() {
        let source = "timeline\n  Responsibilities : a\n  b : c\n  d : e";

        let drawn = rows(source, 36);

        assert_eq!(drawn[0], "Responsibilities ─┬─ a", "{drawn:#?}");
    }

    #[test]
    fn a_long_word_is_broken_or_cut_as_the_settings_say_once_nothing_else_fits() {
        let source = "timeline TD\n  2002 : Supercalifragilisticexpialidocious";

        let broken = rows(source, 20);
        let cut = render_with(&source::prepare(source), Settings::new(20).long_words(LongWords::Cut)).unwrap();

        assert_eq!(broken, ["2002 ─── Supercalifr", "         agilisticex", "         pialidociou", "         s          "]);
        assert_eq!(cut.lines(GlyphSet::Unicode).collect::<Vec<_>>(), ["2002 ─── Supercalif⋯"]);
    }

    #[test]
    fn a_timeline_narrower_than_every_form_is_refused_with_its_narrowest_width() {
        assert_eq!(render("timeline\n  2002 : a\n  2004 : b", 10).err(), Some(Error::TooWide { width: 18, max_width: 10 }));
    }

    #[test]
    fn a_timeline_at_the_event_limit_is_drawn() {
        let source = format!("timeline\n{}", (0..MAX_EVENTS / 2).map(|index| format!("  {index} : event\n")).collect::<String>());

        assert!(render(&source, 80).is_ok());
    }

    #[test]
    fn a_drawing_over_the_canvas_cells_is_too_large() {
        let source = format!("timeline TD\n  p : {}{}", "x".repeat(900), "<br>".repeat(1_200));

        assert!(matches!(render(&source, 1_000), Err(Error::TooLarge { max_cells: MAX_CELLS, .. })));
    }
}
