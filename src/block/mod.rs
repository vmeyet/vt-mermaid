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
    read(&crate::source::prepare(source))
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
    use crate::graph::measure::{emphasized, in_code, rows, violations};
    use crate::graph::{self, Drawing};
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render_placed(&read_source(source)?, Settings::new(max_width))
    }

    fn found_violations(name: &str, source: &str, drawing: &Drawing) -> Vec<String> {
        let diagram = read_source(source).unwrap().diagram.wrapped(drawing.wrap);
        violations(&diagram, drawing).into_iter().map(|found| format!("{name}: {found}")).collect()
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
        let found: Vec<String> = sources("tests/block/diagrams.txt")
            .into_iter()
            .flat_map(|(name, source)| found_violations(&name, &source, &render(&source, 100).unwrap()))
            .collect();

        assert_eq!(found, [""; 0]);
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
        let mut found = Vec::new();
        for (name, source) in sources("corpus/block") {
            if read_source(&source).is_err() {
                continue;
            }
            let drawing = render(&source, 80).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(rows(&drawing.canvas).iter().all(|row| vt_canvas::text_width(row) <= 80), "{name}");
            found.extend(found_violations(&name, &source, &drawing));
        }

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
}
