//! ER diagrams: read as mermaid reads them, then drawn as a graph of tables joined by crow's feet.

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
    Ok(Counts { nodes: diagram.entities.len() + diagram.subgraphs.len(), edges: diagram.relationships.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::graph::measure::{emphasized, in_code, rows, violations_of};
    use crate::graph::{self, Drawing};
    use crate::paint::painted;
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render(&read_source(source)?, Settings::new(max_width))
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in sources("tests/er/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap().canvas).join("\n"));
        }
    }

    #[test]
    fn an_attribute_s_markup_draws_its_cells_bold_or_italic() {
        let source =
            "erDiagram\n  A[\"<b>a</b> b\"] {\n    *int* __id__ PK \"<i>long</i> comment **wrapping** over\"\n    string name\n  }";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["**a**", "*int*", "**id**", "*long*", "**wrapping**"]);
    }

    #[test]
    fn listed_diagrams_keep_the_level_c_invariants() {
        assert_eq!(violations_of(sources("tests/er/diagrams.txt"), 100, read_source, render), [""; 0]);
    }

    #[test]
    fn a_relationship_naming_the_subgraph_an_entity_shares_its_name_with_joins_that_subgraph() {
        let drawing = render("erDiagram\n  subgraph Shop\n    Shop ||--o{ Order : has\n  end", 80).unwrap();

        assert_eq!(
            rows(&drawing.canvas),
            [
                "╭─ Shop ──────╮        ",
                "│             │        ",
                "│             │┼┼─┐    ",
                "│  ┌───────┐  │   │ has",
                "│  │ Order │>o┼───┘    ",
                "│  └───────┘  │        ",
                "│             │        ",
                "│             │        ",
                "╰─────────────╯        "
            ]
        );
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let drawing = render("erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  ORDER }|..|| INVOICE : \"billed in\"", 60).unwrap();

        let ascii: Vec<String> = drawing.canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    /// Every corpus ER diagram mermaid accepts is drawn within 80 columns; only those with wide or zero-width characters,
    /// which the measures miscount, break the level C invariants.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns() {
        let accepted = sources("corpus/er").into_iter().filter(|(_, source)| read_source(source).is_ok());

        let found = violations_of(accepted, 80, read_source, render);

        assert!(found.iter().all(|found| found.contains("unicode")), "{found:#?}");
    }

    #[test]
    fn an_entity_and_an_attribute_comment_draw_their_code_in_the_code_role() {
        let source = "erDiagram\n  A[\"<code>a</code>\"] {\n    int id PK \"<code>x</code> y\"\n  }";

        assert_eq!(in_code(&render(source, 60).unwrap().canvas), ["`a`", "`x`"]);
    }

    #[test]
    fn an_entity_and_a_subgraph_take_their_styles_and_a_relationship_none() {
        let source = "erDiagram\n  subgraph Sales\n    ORDER:::hot {\n      int id\n    }\n  end\n  ORDER ||--o{ ITEM : holds\n  style Sales stroke:#2f9e44,color:#2f9e44\n  classDef hot fill:#fff3bf,stroke:#f08c00";

        insta::assert_snapshot!(painted(&render(source, 60).unwrap().canvas));
    }
}
