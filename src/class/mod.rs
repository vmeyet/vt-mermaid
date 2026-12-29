//! Class diagrams: read as mermaid reads them, then drawn as a graph of boxes with compartments.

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
    let nodes = diagram.classes.len() + diagram.interfaces.len() + diagram.notes.len() + diagram.namespaces.len();
    Ok(Counts { nodes, edges: diagram.relations.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::graph::measure::{emphasized, in_code, rows, violations};
    use crate::graph::{self, Drawing};
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render(&read_source(source)?, Settings::new(max_width))
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in sources("tests/class/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap().canvas).join("\n"));
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let drawing = render("classDiagram\n  Animal <|-- Duck\n  Duck \"1\" *-- \"2\" Wing\n  Duck o.. Pond", 60).unwrap();

        let ascii: Vec<String> = drawing.canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    /// Mermaid shows a member's tags as written and reads its Markdown; a class's label and a relation's read both.
    #[test]
    fn emphasis_markup_is_drawn_left_out_as_mermaid_renders_it() {
        let source = "classDiagram\n  class A[\"<b>Lab</b> **cl**\"] {\n    +<b>bold</b> f()\n    +**md** *it* snake_case\n  }\n  A --> B : <i>rel</i> **r**";

        insta::assert_snapshot!(rows(&render(source, 60).unwrap().canvas).join("\n"));
    }

    #[test]
    fn a_member_s_markdown_draws_its_text_bold_or_italic() {
        let source = "classDiagram\n  class A[\"<b>Lab</b> **cl**\"] {\n    +**md** *it* snake_case\n  }\n  A --> B : <i>rel</i> **r**";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["**Lab**", "**cl**", "**md**", "*it*", "*rel*", "**r**"]);
    }

    #[test]
    fn listed_diagrams_keep_the_level_c_invariants() {
        let found: Vec<String> = sources("tests/class/diagrams.txt")
            .into_iter()
            .flat_map(|(name, source)| {
                let drawing = render(&source, 100).unwrap();
                violations(&read_source(&source).unwrap().wrapped(drawing.wrap), &drawing)
                    .into_iter()
                    .map(move |found| format!("{name}: {found}"))
            })
            .collect();

        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns_keeping_the_level_c_invariants_but_where_listed() {
        let mut found = Vec::new();
        for (name, source) in sources("corpus/class") {
            let Ok(read) = read_source(&source) else { continue };
            let drawing = render(&source, 80).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(rows(&drawing.canvas).iter().all(|row| vt_canvas::text_width(row) <= 80), "{name}");
            found.extend(violations(&read.wrapped(drawing.wrap), &drawing).into_iter().map(|found| format!("{name}: {found}")));
        }

        // One diagram, twice in the corpus: `Payment` stands right under `Order`, beside a third relation.
        found.sort();
        let without_room = "edge 2 Order → Payment label found no room";
        assert_eq!(
            found,
            [
                format!("docs--syntax-grid-layout--L64: {without_room}"),
                format!("e2e--diagrams-grid-pr-check-03-class-placement-map: {without_room}"),
            ]
        );
    }

    #[test]
    fn a_pair_of_classes_joined_both_ways_keeps_the_label_of_one_relation() {
        let drawing = render("classDiagram\n  classA <|-- classB\n  classA --|> classB : Inheritance", 80).unwrap();

        assert_eq!(
            rows(&drawing.canvas),
            [
                "┌────────┐     ",
                "│ classA │     ",
                "└───────┬┘     ",
                "  ▵     │      ",
                "  │ Inheritance",
                "  └────┐▿      ",
                "    ┌──┴─────┐ ",
                "    │ classB │ ",
                "    └────────┘ ",
            ]
        );
    }

    #[test]
    fn a_class_label_and_a_relation_label_draw_their_code_in_the_code_role() {
        let source = "classDiagram\n  class A[\"<code>Lab</code>\"]\n  A --> B : <code>rel</code>";

        assert_eq!(in_code(&render(source, 60).unwrap().canvas), ["`Lab`", "`rel`"]);
    }
}
