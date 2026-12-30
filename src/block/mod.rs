//! Block diagrams: read as mermaid reads them, then drawn as a graph whose blocks stand where the source puts them.

mod diagram;
mod layout;
mod parse;

#[cfg(any(test, fuzzing))]
use crate::error::Error;
#[cfg(fuzzing)]
use crate::graph::Counts;

pub(crate) use diagram::read;

/// Reads `source` as [`read`] does, for the tests that start from a source.
#[cfg(test)]
fn read_source(source: &str) -> Result<crate::graph::Placed, Error> {
    read(&crate::source::prepare(source), crate::settings::Styles::Drawn)
}

/// Reads `source` within the limits `render` draws; the blocks counted are those it shows, composites and spaces
/// included.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    fn shown(blocks: &[parse::Block]) -> usize {
        blocks.iter().map(|block| 1 + shown(&block.children)).sum()
    }
    let diagram = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { nodes: shown(&diagram.blocks), edges: diagram.edges.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::error::{MAX_COLUMNS, MAX_NODES, MAX_WIDTH};
    use crate::graph::diagram::Diagram;
    use crate::graph::measure::{emphasized, in_code, rows, violations_of};
    use crate::graph::{self, Drawing};
    use crate::paint::painted;
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render_placed(&read_source(source)?, Settings::new(max_width))
    }

    fn diagram_of(source: &str) -> Result<Diagram, Error> {
        read_source(source).map(|placed| placed.diagram)
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in sources("tests/block/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap().canvas).join("\n"));
        }
    }

    #[test]
    fn a_block_s_tags_draw_its_text_bold_or_italic() {
        let source = "block-beta\n  a[\"<b>bold</b> **md**\"] b[\"<i>it</i>\"]\n  a -- \"<em>go</em>\" --> b";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["**bold**", "*go*", "*it*"]);
    }

    #[test]
    fn a_repeated_edge_is_one_line_with_its_count_across_and_down() {
        let across = render("block-beta\n  columns 3\n  A space B\n  A --> B\n  A --> B", 60).unwrap();
        let down = render("block-beta\n  columns 1\n  A\n  B\n  A --> B\n  A --> B", 60).unwrap();

        assert_eq!(rows(&across.canvas)[1], "│ A ├─────×2─────►│ B │");
        assert_eq!(rows(&down.canvas)[3..6].iter().map(|row| row.trim_end()).collect::<Vec<_>>(), ["  │", "  │ ×2", "  ▼"]);
    }

    #[test]
    fn listed_diagrams_keep_the_level_c_invariants() {
        assert_eq!(violations_of(sources("tests/block/diagrams.txt"), 100, diagram_of, render), [""; 0]);
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let drawing = render("block\n  columns 2\n  a[\"Start\"] b((\"Stop\"))\n  a -- \"go\" --> b", 60).unwrap();

        let ascii: Vec<String> = drawing.canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    /// Every corpus block diagram mermaid accepts is drawn within 80 columns and keeps the level C invariants.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns() {
        let accepted = sources("corpus/block").into_iter().filter(|(_, source)| read_source(source).is_ok());

        let found = violations_of(accepted, 80, diagram_of, render);

        assert_eq!(found, [""; 0]);
    }

    #[test]
    fn a_block_spanning_the_column_limit_is_drawn_and_one_more_is_refused() {
        let at_the_limit = format!("block\n  a:{MAX_COLUMNS}\n");
        let over = format!("block\n  a:{}\n", MAX_COLUMNS + 1);

        assert!(render(&at_the_limit, MAX_WIDTH).is_ok());
        assert_eq!(render(&over, MAX_WIDTH).err(), Some(Error::TooManyColumns { columns: MAX_COLUMNS + 1 }));
    }

    #[test]
    fn composites_nested_to_the_block_limit_are_too_large_to_route() {
        let source = format!("block\n{}  a\n{}", "  block\n".repeat(MAX_NODES - 1), "  end\n".repeat(MAX_NODES - 1));

        assert!(matches!(render(&source, MAX_WIDTH), Err(Error::TooWide { .. } | Error::TooLarge { .. })));
    }

    #[test]
    fn a_block_and_an_edge_label_draw_their_code_in_the_code_role() {
        let source = "block-beta\n  a[\"<code>x</code>\"] b\n  a -- \"<code>go</code>\" --> b";

        assert_eq!(in_code(&render(source, 60).unwrap().canvas), ["`x`", "`go`"]);
    }

    #[test]
    fn a_block_and_a_composite_take_their_styles_and_an_edge_none() {
        let source = "block\n  columns 1\n  A block:g[\"Group\"]\n    B\n  end\n  A --> B\n  classDef hot fill:#ffc9c9,stroke:#e03131\n  class A hot\n  style g stroke:#1971c2,color:#1971c2";

        insta::assert_snapshot!(painted(&render(source, 60).unwrap().canvas));
    }
}
