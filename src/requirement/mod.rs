//! Requirement diagrams: read as mermaid reads them, then drawn as a graph of boxes joined by the relations between them.

mod diagram;
mod parse;

#[cfg(any(test, fuzzing))]
use crate::error::Error;
#[cfg(fuzzing)]
use crate::graph::Counts;

pub(crate) use diagram::read;

/// Reads `source` as [`read`] does, for the tests that start from a source.
#[cfg(test)]
pub(crate) fn read_source(source: &str) -> Result<crate::graph::diagram::Diagram, Error> {
    read(&crate::source::prepare(source), crate::settings::Styles::Drawn)
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    let diagram = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { nodes: diagram.requirements.len() + diagram.elements.len(), edges: diagram.relations.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::graph::measure::{emphasized, rows, violations};
    use crate::graph::{self, Drawing};
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render(&read_source(source)?, Settings::new(max_width))
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in sources("tests/requirement/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap().canvas).join("\n"));
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let source = "requirementDiagram\n  requirement a {\n    id: 1\n  }\n  element b {\n  }\n  element c {\n  }\n  a - contains -> b\n  c - satisfies -> a";

        let ascii: Vec<String> = render(source, 60).unwrap().canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    #[test]
    fn a_name_s_and_a_field_s_markup_draw_their_text_bold_or_italic() {
        let source = "requirementDiagram\n  requirement \"__a__\" {\n    text: \"**b** _c_ <i>d</i>\"\n  }";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["**a**", "**b**", "*c*", "*d*"]);
    }

    /// Every corpus requirement diagram is drawn within 80 columns and keeps the level C invariants.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns_keeping_the_level_c_invariants() {
        let mut found = Vec::new();
        for (name, source) in sources("corpus/requirement") {
            let read = read_source(&source).unwrap_or_else(|error| panic!("{name}: {error}"));
            let drawing = render(&source, 80).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(rows(&drawing.canvas).iter().all(|row| vt_canvas::text_width(row) <= 80), "{name}");
            found.extend(violations(&read.wrapped(drawing.wrap), &drawing).into_iter().map(|found| format!("{name}: {found}")));
        }

        assert_eq!(found, [""; 0]);
    }
}
