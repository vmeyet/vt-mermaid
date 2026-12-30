//! Architecture diagrams: read as mermaid reads them, then drawn as a graph of services on a grid, each edge
//! through the sides it names.

mod diagram;
mod parse;

#[cfg(any(test, fuzzing))]
use crate::error::Error;
#[cfg(fuzzing)]
use crate::graph::Counts;

pub(crate) use diagram::read;

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    let diagram = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { nodes: diagram.groups.len() + diagram.nodes.len(), edges: diagram.edges.len() })
}

/// Reads `source` as [`read`] does, for the tests that start from a source.
#[cfg(test)]
pub(crate) fn read_source(source: &str) -> Result<crate::graph::diagram::Diagram, Error> {
    read(&crate::source::prepare(source), crate::settings::Styles::Drawn)
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::error::{MAX_AREA, MAX_EDGES, MAX_NODES, MAX_WIDTH};
    use crate::graph::measure::{emphasized, rows, violations};
    use crate::graph::{self, Drawing};
    use crate::settings::Settings;
    use crate::source::listed as sources;

    fn render(source: &str, max_width: u16) -> Result<Drawing, Error> {
        graph::render(&read_source(source)?, Settings::new(max_width))
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in sources("tests/architecture/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap().canvas).join("\n"));
        }
    }

    #[test]
    fn a_service_s_markdown_draws_its_text_bold_or_italic() {
        let source = "architecture-beta\n  group g(cloud)[**Cloud** <b>x</b>]\n  service db(database)[*Data* base] in g";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["**Cloud**", "*Data*"]);
    }

    #[test]
    fn listed_diagrams_keep_the_level_c_invariants() {
        let found: Vec<String> = sources("tests/architecture/diagrams.txt")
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

    /// 14 groups of 13 services and 4 junctions, 200 nodes: in each group a row of six services, five more hanging
    /// under the first five, and a group under each of the first ten, 150 edges.
    fn at_the_limits() -> String {
        let group = |group: usize| {
            let services: String = (0..13).map(|index| format!("  service s{group}x{index}[Service {index}] in g{group}\n")).collect();
            let row: String = (1..6).map(|index| format!("  s{group}x{}:R --> L:s{group}x{index}\n", index - 1)).collect();
            let under: String = (0..5).map(|index| format!("  s{group}x{index}:B --> T:s{group}x{}\n", index + 6)).collect();
            format!("  group g{group}[Group {group}]\n{services}{row}{under}")
        };
        let groups: String = (0..14).map(group).collect();
        let between: String = (1..=10).map(|group| format!("  s{}x10:B --> T:s{group}x0\n", group - 1)).collect();
        format!("architecture-beta\n{groups}{between}{}", (0..4).map(|index| format!("  junction j{index}\n")).collect::<String>())
    }

    #[test]
    fn a_diagram_at_the_node_and_edge_limits_is_drawn() {
        let source = at_the_limits();
        let read = parse::parse(&source, parse::Limits::DRAWN).unwrap();

        let drawn = render(&source, MAX_WIDTH);

        assert_eq!((read.groups.len() + read.nodes.len(), read.edges.len()), (MAX_NODES, MAX_EDGES));
        assert!(drawn.is_ok(), "{:?}", drawn.err());
    }

    #[test]
    fn groups_nested_to_the_node_limit_are_too_large_to_route() {
        let groups: String = (1..MAX_NODES - 1).map(|index| format!("  group g{index} in g{}\n", index - 1)).collect();
        let source = format!("architecture-beta\n  group g0\n{groups}  service deep in g{}\n", MAX_NODES - 2);

        let drawn = render(&source, MAX_WIDTH);

        assert!(matches!(drawn, Err(Error::TooLarge { max_cells: MAX_AREA, .. })), "{:?}", drawn.map(|drawing| drawing.canvas.width()));
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let source = "architecture-beta\n  group api(cloud)[API]\n  service db(database)[Database] in api\n  service server(server)[Server] in api\n  junction j\n  server:R -[reads]-> L:db\n  server:B -- T:j";
        let drawing = render(source, 60).unwrap();

        let ascii: Vec<String> = drawing.canvas.lines(GlyphSet::Ascii).collect();
        insta::assert_snapshot!(ascii.join("\n"));
    }

    #[test]
    fn a_junction_is_a_dot_where_its_edges_meet_not_a_crossing() {
        let source = "architecture-beta\n  service a\n  service b\n  service c\n  junction j\n  a:R -- L:j\n  b:B -- T:j\n  j:R -- L:c";
        let drawing = render(source, 80).unwrap();

        let junction = drawing.nodes[3];
        let row: Vec<char> = rows(&drawing.canvas)[usize::from(junction.y)].chars().collect();
        assert_eq!(row[usize::from(junction.x)], '⬤');
    }

    #[test]
    fn an_alignment_places_members_no_edge_places() {
        let drawing = render("architecture-beta\n  service a\n  service b\n  service c\n  align column a b\n  align row b c", 80).unwrap();

        let [a, b, c] = [0, 1, 2].map(|index| drawing.nodes[index]);
        assert_eq!((a.x, b.y), (b.x, c.y));
        assert!(b.y > a.y && c.x > b.x, "{:?}", drawing.nodes);
    }

    #[test]
    fn an_edge_leaves_and_joins_through_the_sides_it_names_though_others_are_nearer() {
        let drawing = render("architecture-beta\n  service a\n  service b\n  a:T -- B:b\n  a:L -- R:b", 80).unwrap();

        assert_eq!(rows(&drawing.canvas)[..3], ["  ┌───┐  ", "  │ b ├─┐", "  └─┬─┘ │"]);
        assert_eq!(rows(&drawing.canvas)[6..], ["  ┌─┴─┐ │", "┌─┤ a │ │", "│ └───┘ │", "└───────┘"]);
    }

    #[test]
    fn a_loop_through_one_side_comes_back_through_another_cell_of_it() {
        let drawing = render("architecture-beta\n  service a\n  a:T -- T:a", 80).unwrap();

        assert_eq!(rows(&drawing.canvas), [" ┌─┐ ", " │ │ ", "┌┴─┴┐", "│ a │", "└───┘"]);
    }

    #[test]
    fn a_loop_through_a_side_of_one_cell_comes_back_through_the_next_side_round() {
        let drawing = render("architecture-beta\n  service a\n  a:R -- R:a", 80).unwrap();

        assert_eq!(rows(&drawing.canvas), ["┌───┐  ", "│ a ├─┐", "└─┬─┘ │", "  │   │", "  └───┘"]);
    }

    #[test]
    fn a_diagram_with_only_a_title_draws_its_title() {
        let drawing = render("architecture-beta title Payments", 80).unwrap();

        assert_eq!(rows(&drawing.canvas), ["Payments"]);
    }

    #[test]
    fn a_title_wider_than_allowed_wraps_to_the_width() {
        let drawing = render("architecture-beta\n  title A title far wider than the twenty columns allowed\n  service a", 20).unwrap();

        let title = ["A title far wider", " than the twenty ", " columns allowed "];
        assert_eq!(rows(&drawing.canvas)[..3], title);
    }

    /// Every corpus architecture diagram mermaid accepts is drawn within 80 columns, keeping the level C invariants.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns() {
        let mut found = Vec::new();
        for (name, source) in sources("corpus/architecture") {
            let Ok(read) = read_source(&source) else { continue };
            let drawing = render(&source, 80).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(rows(&drawing.canvas).iter().all(|row| vt_canvas::text_width(row) <= 80), "{name}");
            found.extend(violations(&read.wrapped(drawing.wrap), &drawing).into_iter().map(|found| format!("{name}: {found}")));
        }

        assert_eq!(found, [""; 0]);
    }
}
