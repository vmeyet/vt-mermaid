//! State diagrams: read as mermaid reads them, then drawn as a graph.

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
    let state = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { nodes: state.nodes.len(), edges: state.edges.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::{Canvas, GlyphSet};

    use super::*;
    use crate::Paint;
    use crate::graph::{
        self,
        measure::{emphasized, in_code, rows},
    };
    use crate::paint::painted;
    use crate::settings::{Settings, Styles};
    use crate::source::listed;

    const STYLED: &str = "stateDiagram-v2\n  [*] --> Pressed\n  Pressed --> Dropped:::gone\n  classDef gone fill:#ffc9c9,stroke:#e03131,color:#1a1a1a\n  classDef added stroke:#2f9e44,stroke-width:4px\n  class Pressed added";

    #[test]
    fn a_filled_state_keeps_its_fill_on_the_rule_under_its_label() {
        let source = "stateDiagram-v2\n  state \"Long name\" as A\n  A: line one\n  A: line two\n  A --> B\n  style A fill:#ff0000";

        insta::assert_snapshot!(painted(&render_with(source, Settings::new(60)).unwrap()));
    }

    #[test]
    fn a_class_style_draws_its_colours_and_line_on_the_states_given_it() {
        insta::assert_snapshot!(painted(&render_with(STYLED, Settings::new(60)).unwrap()));
    }

    #[test]
    fn a_composite_style_draws_its_border_and_its_title_and_no_fill_nor_its_regions() {
        let source = "stateDiagram-v2\n  state Late {\n    A\n    --\n    B\n  }\n  Late --> Done\n  classDef hot fill:#ffc9c9,stroke:#e03131,stroke-width:4px\n  class Late hot\n  style Late color:#1971c2";

        insta::assert_snapshot!(painted(&render_with(source, Settings::new(60)).unwrap()));
    }

    #[test]
    fn styles_ignored_draw_the_states_as_without_them() {
        let unstyled = "stateDiagram-v2\n  [*] --> Pressed\n  Pressed --> Dropped";
        let ignored = Settings::new(60).styles(Styles::Ignored);

        let rows = |source: &str| crate::render_with(source, ignored).unwrap().rows(GlyphSet::Unicode).collect::<Vec<_>>();
        assert_eq!(rows(STYLED), rows(unstyled));
    }

    fn render_with(source: &str, settings: Settings) -> Result<Canvas<Paint>, Error> {
        graph::render(&read_source(source)?, settings).map(|drawing| drawing.canvas)
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in listed("tests/state/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render_with(&source, Settings::new(100)).unwrap()).join("\n"));
        }
    }

    #[test]
    fn a_state_s_description_and_a_transition_draw_their_code_in_the_code_role() {
        let source = "stateDiagram-v2\n  A : <code>a</code> b\n  A --> B : <code>t</code>";

        assert_eq!(in_code(&render_with(source, Settings::new(60)).unwrap()), ["`a`", "`t`"]);
    }

    #[test]
    fn a_state_s_description_and_a_transition_draw_their_font_awesome_icons() {
        let source = "stateDiagram-v2\n  A : fa:fa-check done\n  A --> B : fa:fa-arrow-right next";

        let rows: Vec<String> = render_with(source, Settings::new(60)).unwrap().lines(GlyphSet::Unicode).collect();
        assert!(rows.iter().any(|row| row.contains("✓ done")) && rows.iter().any(|row| row.contains("→ next")));
    }

    #[test]
    fn a_state_s_description_and_a_composite_title_draw_their_emphasis() {
        let source = "stateDiagram-v2\n  A : <b>a</b> b\n  A : *c*\n  A --> C : <i>d</i>\n  state \"<em>f</em> **g**\" as C {\n    D\n  }";

        assert_eq!(emphasized(&render_with(source, Settings::new(60)).unwrap()), ["**a**", "*c*", "*d*", "*f*"]);
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let canvas = render_with("stateDiagram-v2\n  state c <<choice>>\n  [*] --> c\n  c --> A\n  A --> [*]", Settings::new(40)).unwrap();

        let ascii: Vec<String> = canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    /// Every corpus diagram mermaid accepts is drawn within 80 columns, each node and label whole, each edge joining
    /// both its ends and nothing overlapping; only a label left without room is let through, in the diagrams that fit
    /// packed only, a layout keeping none.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns_keeping_the_level_c_invariants() {
        let mut found = Vec::new();
        for (name, source) in listed("corpus/state") {
            let Ok(measures) = read_source(&source).and_then(|written| graph::measured(&written, 80)) else { continue };
            let packed = name.contains("should-render-edge-labels-correctly");
            let let_through = |found: &String| packed && found.ends_with("label found no room");
            found.extend(measures.violations.into_iter().filter(|found| !let_through(found)).map(|found| format!("{name}: {found}")));
        }

        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn a_sideways_note_too_wide_goes_under_its_state() {
        let source = "stateDiagram-v2\n  A --> B\n  note right of A : a note far too long to stand beside its state";

        let beside = rows(&render_with(source, Settings::new(100)).unwrap());
        let under = rows(&render_with(source, Settings::new(40)).unwrap());

        assert!(beside[1].contains("├╌"), "{beside:?}");
        assert!(under.len() > beside.len() + 3, "{under:?}");
    }
}
