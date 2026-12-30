//! Edges a source repeats: those a reader could not tell apart are drawn as one line with their count on it, `×4`.

use std::collections::HashMap;

use vt_canvas::LineKind;

use super::Drawing;
use super::budget::Budget;
use super::diagram::{Diagram, Edge, End, Head, Sides};
use crate::error::Error;
use crate::label::Label;
use crate::markup::Markup;
use crate::paint::Rgb;
use crate::settings::Settings;

/// What a reader sees of an edge without a text: two edges alike in all of it look the same.
#[derive(PartialEq, Eq, Hash)]
struct Look {
    from: End,
    to: End,
    line: LineKind,
    colour: Option<Rgb>,
    start: Head,
    end: Head,
    sides: Option<Sides>,
}

impl Look {
    /// None for an edge with a text of its own, which always keeps its line.
    fn of(edge: &Edge) -> Option<Self> {
        let texts = [&edge.label, &edge.start_label, &edge.end_label];
        texts.iter().all(|text| text.is_none()).then(|| Self {
            from: edge.from,
            to: edge.to,
            line: edge.style.line_or(edge.kind),
            colour: edge.style.stroke,
            start: edge.start,
            end: edge.end,
            sides: edge.sides,
        })
    }
}

/// Draws `written` with `draw`, its repeats counted; else, when no such drawing is found, with a line for each in the
/// steps left.
pub(super) fn drawn(
    written: &Diagram,
    settings: Settings,
    draw: impl Fn(&Diagram, &mut Budget) -> Result<Drawing, Error>,
) -> Result<Drawing, Error> {
    let mut budget = Budget::new(settings.max_steps);
    let counted = counted(written);
    let drawing = draw(&counted, &mut budget);
    if drawing.is_ok() || counted.edges.len() == written.edges.len() {
        return drawing;
    }
    draw(written, &mut budget).or(drawing)
}

/// `written` as `drawing` shows it: its repeats counted, or a line for each.
#[cfg(any(test, feature = "measure"))]
pub(super) fn as_drawn(written: &Diagram, drawing: &Drawing) -> Diagram {
    if drawing.routes.len() == written.edges.len() { written.clone() } else { counted(written) }
}

/// `diagram` with the edges that look the same made one, in the place of the first, their count as its label.
fn counted(diagram: &Diagram) -> Diagram {
    let mut times: HashMap<Look, usize> = HashMap::new();
    for look in diagram.edges.iter().filter_map(Look::of) {
        *times.entry(look).or_default() += 1;
    }
    let edges = diagram.edges.iter().filter_map(|edge| match Look::of(edge) {
        Some(look) => times.remove(&look).map(|times| repeated(edge, times)),
        None => Some(edge.clone()),
    });
    Diagram { edges: edges.collect(), ..diagram.clone() }
}

fn repeated(edge: &Edge, times: usize) -> Edge {
    let label = (times > 1).then(|| Label::single_line(&format!("×{times}"), Markup::None));
    Edge { label, times, ..edge.clone() }
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::graph::measure::rows;
    use crate::graph::{measured, render};
    use crate::{Paint, Role, architecture, class, er, flowchart, state};

    fn drawing(diagram: &Diagram) -> Vec<String> {
        assert_eq!(measured(diagram, 80).unwrap().violations, Vec::<String>::new());
        rows(&render(diagram, Settings::new(80)).unwrap().canvas).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    fn flowchart_rows(source: &str) -> Vec<String> {
        drawing(&flowchart::read_source(source).unwrap())
    }

    fn times(source: &str) -> Vec<usize> {
        counted(&flowchart::read_source(source).unwrap()).edges.iter().map(|edge| edge.times).collect()
    }

    #[test]
    fn a_repeated_edge_is_one_line_with_its_count_on_it() {
        assert_eq!(
            flowchart_rows("flowchart LR\n  A --> B\n  A --> B\n  A --> B\n  A --> B"),
            ["┌───┐       ┌───┐", "│ A ├──×4──►│ B │", "└───┘       └───┘"]
        );
    }

    #[test]
    fn a_line_going_down_or_up_stays_whole_beside_its_count() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A --> B\n  A --> B"),
            ["┌───┐", "│ A │", "└─┬─┘", "  │", "  │ ×2", "  ▼", "┌───┐", "│ B │", "└───┘"]
        );
    }

    #[test]
    fn a_count_is_signed_with_an_x_in_ascii() {
        let diagram = flowchart::read_source("flowchart LR\n  A --> B\n  A --> B\n  A --> B\n  A --> B").unwrap();
        let ascii: Vec<String> = render(&diagram, Settings::new(80)).unwrap().canvas.lines(GlyphSet::Ascii).collect();

        assert_eq!(ascii, ["+---+       +---+", "| A +--x4-->| B |", "+---+       +---+"]);
    }

    #[test]
    fn a_repeated_loop_is_one_loop_with_its_count_beside_it() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A --> A\n  A --> A\n  A --> A"),
            ["┌───┐", "│   ├──┐", "│ A │  │ ×3", "│   │◄─┘", "└───┘"]
        );
        assert_eq!(flowchart_rows("flowchart LR\n  A --> A\n  A --> A"), ["┌───┐", "│ A │", "└┬──┘", " │ ▲", " └─┘ ×2"]);
    }

    #[test]
    fn edges_repeated_both_ways_are_a_pair_each_with_its_count() {
        assert_eq!(
            flowchart_rows("flowchart TB\n  A --> B\n  A --> B\n  B --> A\n  B --> A\n  B --> A"),
            ["  ┌───┐", "  │ A │", "  └┬──┘", "   │ ▲", "×2 │ │ ×3", "   ▼ │", "  ┌──┴┐", "  │ B │", "  └───┘"]
        );
    }

    #[test]
    fn repeats_are_drawn_a_line_each_where_their_counted_line_finds_no_path() {
        let source = "stateDiagram-v2\n  state f <<fork>>\n  state c <<choice>>\n  c --> f\n  c --> f\n  S2 --> [*]\n  S2 --> [*]\n  \
            c --> S1\n  c --> S1\n  S2 --> f\n  S1 --> c\n  S1 --> c\n  S1 --> c\n  f --> c\n  S2 --> S2\n  S0 --> c\n  S0 --> c";
        let diagram = state::read_source(source).unwrap();

        let drawing = render(&diagram, Settings::new(80)).unwrap();

        assert!(matches!(render(&counted(&diagram), Settings::new(80)), Err(Error::Unroutable { .. })));
        assert_eq!(drawing.routes.len(), diagram.edges.len());
        assert_eq!(measured(&diagram, 80).unwrap().violations, Vec::<String>::new());
    }

    #[test]
    fn a_count_is_drawn_in_the_role_and_the_colour_of_its_line() {
        let source = "flowchart LR\n  A --> B\n  A --> B\n  linkStyle default stroke:#ff0000,color:#00ff00";
        let drawing = render(&flowchart::read_source(source).unwrap(), Settings::new(80)).unwrap();

        let run = drawing.canvas.rows(GlyphSet::Unicode).flatten().find(|run| run.text.contains("×2")).unwrap();
        assert_eq!(run.role, Paint { colour: Some(Rgb::new(255, 0, 0)), ..Role::Edge.into() });
    }

    #[test]
    fn edges_a_reader_can_tell_apart_are_not_counted() {
        assert_eq!(times("flowchart LR\n  A --> B\n  B --> A"), [1, 1]);
        assert_eq!(times("flowchart LR\n  A --> B\n  A -.-> B\n  A ==> B\n  A --- B\n  A <--> B"), [1; 5]);
        assert_eq!(times("flowchart LR\n  A --> B\n  A --> B\n  linkStyle 1 stroke:red"), [1, 1]);
        assert_eq!(times("flowchart LR\n  A -->|go| B\n  A -->|go| B"), [1, 1]);
    }

    #[test]
    fn edges_told_apart_by_what_no_reader_sees_are_counted() {
        assert_eq!(times("flowchart LR\n  A --> B\n  A ----> B\n  A --> B\n  linkStyle 2 color:red"), [3]);
    }

    #[test]
    fn a_count_stands_in_the_place_of_the_first_of_its_edges() {
        let counted = counted(&flowchart::read_source("flowchart LR\n  A --> B\n  B --> C\n  A -->|go| B\n  A --> B").unwrap());

        let edges: Vec<(&str, usize)> = counted.edges.iter().map(|edge| (counted.name(edge.to), edge.times)).collect();
        assert_eq!(edges, [("B", 2), ("C", 1), ("B", 1)]);
    }

    #[test]
    fn a_text_at_an_end_of_a_relation_keeps_its_line() {
        let relations = |source: &str| counted(&class::read_source(source).unwrap()).edges.len();

        assert_eq!(relations("classDiagram\n  A --> B\n  A --> B"), 1);
        assert_eq!(relations("classDiagram\n  A \"1\" --> B\n  A \"1\" --> B"), 2);
    }

    #[test]
    fn every_kind_laid_out_as_a_graph_counts_the_edges_it_repeats() {
        let upright = |diagram: Result<Diagram, Error>| drawing(&diagram.unwrap()).iter().any(|row| row.ends_with("│ ×2"));

        assert!(upright(state::read_source("stateDiagram-v2\n  A --> B\n  A --> B")));
        assert!(upright(class::read_source("classDiagram\n  A --> B\n  A --> B")));
        assert!(upright(er::read_source("erDiagram\n  A ||--o{ B : \"\"\n  A ||--o{ B : \"\"")));
        assert!(upright(architecture::read_source(
            "architecture-beta\n  service a(server)[A]\n  service b(server)[B]\n  a:B --> T:b\n  a:B --> T:b"
        )));
    }

    #[test]
    fn many_thousands_of_repeated_edges_are_counted_in_one_pass() {
        let diagram = flowchart::read_source("flowchart LR\n  A --> B\n  B --> A").unwrap();
        let edges = diagram.edges.iter().cycle().take(200_000).cloned().collect();

        let counted = counted(&Diagram { edges, ..diagram });

        assert_eq!(counted.edges.iter().map(|edge| edge.times).collect::<Vec<_>>(), [100_000, 100_000]);
    }
}
