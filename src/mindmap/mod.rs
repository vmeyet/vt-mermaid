//! Mindmaps: read as mermaid reads them, then drawn as an outline, each topic under its parent.

mod diagram;
mod parse;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::Error;
use crate::outline;
use crate::settings::Settings;
use crate::source::Prepared;

/// Draws `prepared` as `settings` say; a mindmap without a topic is an empty canvas.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    outline::render(&diagram::read(prepared)?, settings)
}

/// How much a mindmap holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Its topics, the root included.
    pub topics: usize,
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|topics| Counts { topics: topics.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::error::{MAX_SOURCE_BYTES, MAX_TOPICS, MAX_WIDTH};
    use crate::graph::measure::emphasized;
    use crate::label::{Label, Wrap};
    use crate::outline::reader::{self, paths};
    use crate::settings::LongWords;
    use crate::source::{self, listed};

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_30_and_80_columns() {
        for (name, source) in listed("tests/mindmap/diagrams.txt") {
            for width in [30, 80] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let canvas = render("mindmap\n  Plan\n    Build\n      Cost\n    Run\n      Cost of one more person", 20).unwrap();

        insta::assert_snapshot!(canvas.lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    #[test]
    fn a_reader_tells_each_topic_s_parent_and_two_of_one_name_apart() {
        let source = "mindmap\n  Plan\n    Build\n      Cost\n        Tools\n      Risks\n    Run\n      Cost\n      Risks\n   Late";

        for width in [11, 16, 80] {
            assert_eq!(
                paths(&rows(source, width)),
                [
                    "Plan",
                    "Plan/Build",
                    "Plan/Build/Cost",
                    "Plan/Build/Cost/Tools",
                    "Plan/Build/Risks",
                    "Plan/Run",
                    "Plan/Run/Cost",
                    "Plan/Run/Risks",
                    "Plan/Late"
                ],
                "at {width}"
            );
        }
    }

    /// Each topic's parent as mermaid's db has it, and its text as it reads on one line, no blank in it.
    fn topics(source: &str) -> Result<Vec<(Option<usize>, String)>, Error> {
        let prepared = source::prepare(source);
        let (topics, outline) = (parse::read(&prepared, parse::Limits::DRAWN)?, diagram::read(&prepared)?);
        let text = |text: &str| Label::broken_as_written(text, outline.markup, Wrap::to(usize::MAX, LongWords::Break)).lines.concat();
        Ok(topics.iter().zip(&outline.items).map(|(topic, item)| (topic.parent, unspaced(&text(&item.text)))).collect())
    }

    fn unspaced(text: &str) -> String {
        text.split_whitespace().collect()
    }

    /// Every corpus mindmap is drawn within 30 to 120 columns, its topics read back whole, in order, each under its
    /// parent.
    #[test]
    fn corpus_diagrams_read_back_with_every_topic_whole_under_its_parent() {
        for (name, source) in listed("corpus/mindmap") {
            let Ok(topics) = topics(&source) else { continue };
            for width in [30, 40, 80, 120] {
                let rows = rows(&source, width);
                assert!(rows.iter().all(|row| vt_canvas::text_width(row) <= usize::from(width)), "{name} at {width}: {rows:#?}");
                let read: Vec<(Option<usize>, String)> =
                    reader::read(&rows).into_iter().map(|topic| (topic.parent, unspaced(&topic.text))).collect();
                assert_eq!(read, topics, "{name} at {width}: {rows:#?}");
            }
        }
    }

    #[test]
    fn markup_is_drawn_bold_or_italic_and_quotes_outside_an_outline_as_written() {
        let source = "mindmap\n  a **b**\n    <i>c</i>\n    \"d\"";

        assert_eq!(rows(source, 80), ["a b    ", "├── c  ", "└── \"d\""]);
        assert_eq!(emphasized(&render(source, 80).unwrap()), ["**b**", "*c*"]);
    }

    #[test]
    fn a_mindmap_without_a_topic_is_an_empty_canvas() {
        assert_eq!(rows("mindmap\n\n", 80), [""; 0]);
    }

    #[test]
    fn a_mindmap_at_the_topic_limit_is_drawn() {
        let source = format!("mindmap\nroot\n{}", " topic\n".repeat(MAX_TOPICS - 1));

        assert_eq!(rows(&source, 80).len(), MAX_TOPICS);
    }

    /// Indents alone bring topics nested one by one to the source's limit, at a depth 1000 columns still hold.
    #[test]
    fn topics_nested_to_the_source_limit_are_drawn_wide_and_refused_narrow() {
        let source = format!("mindmap\n{}", (0..360).map(|indent| format!("{}a\n", " ".repeat(indent))).collect::<String>());

        assert!((MAX_SOURCE_BYTES - 1_000..=MAX_SOURCE_BYTES).contains(&source.len()), "{}", source.len());
        assert_eq!(rows(&source, MAX_WIDTH).len(), 360);
        assert_eq!(render(&source, 80).err(), Some(Error::TooWide { width: 719, max_width: 80 }));
    }
}
