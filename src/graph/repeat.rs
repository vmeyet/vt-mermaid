//! Edges a source repeats: those a reader could not tell apart are drawn as one line with their count on it, `×4`,
//! after their label when they have one, `read ×4`.

use std::collections::HashMap;

use vt_canvas::LineKind;

use super::Drawing;
use super::budget::Budget;
use super::diagram::{Diagram, Edge, End, Head, Sides};
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::paint::Rgb;
use crate::settings::Settings;

/// What a reader sees of an edge: two edges alike in all of it look the same.
#[derive(PartialEq, Eq, Hash)]
struct Look<'a> {
    from: End,
    to: End,
    line: LineKind,
    colour: Option<Rgb>,
    start: Head,
    end: Head,
    sides: Option<Sides>,
    /// Its label and the texts at its ends, then their colour when it has any.
    texts: [Option<&'a Label>; 3],
    text_colour: Option<Rgb>,
}

impl<'a> Look<'a> {
    fn of(edge: &'a Edge) -> Self {
        let texts = [&edge.label, &edge.start_label, &edge.end_label].map(Option::as_ref);
        Self {
            from: edge.from,
            to: edge.to,
            line: edge.style.line_or(edge.kind),
            colour: edge.style.stroke,
            start: edge.start,
            end: edge.end,
            sides: edge.sides,
            texts,
            text_colour: edge.style.colour.filter(|_| texts.iter().any(Option::is_some)),
        }
    }
}

/// Which repeats are drawn as one line with their count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Counted {
    All,
    /// Only the edges without a text of their own.
    WithoutText,
    None,
}

impl Counted {
    /// Each way to draw a diagram, the one with the fewest lines first.
    const EACH: [Self; 3] = [Self::All, Self::WithoutText, Self::None];

    fn holds(self, edge: &Edge) -> bool {
        match self {
            Self::All => true,
            Self::WithoutText => [&edge.label, &edge.start_label, &edge.end_label].iter().all(|text| text.is_none()),
            Self::None => false,
        }
    }

    /// `diagram` with the edges it holds that look the same made one, in the place of the first, their count after their
    /// label.
    fn of(self, diagram: &Diagram) -> Diagram {
        let mut times: HashMap<Look<'_>, usize> = HashMap::new();
        for edge in diagram.edges.iter().filter(|edge| self.holds(edge)) {
            *times.entry(Look::of(edge)).or_default() += 1;
        }
        let edges = diagram.edges.iter().filter_map(|edge| {
            if self.holds(edge) { times.remove(&Look::of(edge)).map(|times| repeated(edge, times)) } else { Some(edge.clone()) }
        });
        Diagram { edges: edges.collect(), ..diagram.clone() }
    }
}

/// Draws `written` with `draw`, its repeats counted; else, when no such drawing is found, with fewer of them counted, then
/// a line for each, in the steps left.
pub(super) fn drawn(
    written: &Diagram,
    settings: Settings,
    draw: impl Fn(&Diagram, &mut Budget) -> Result<Drawing, Error>,
) -> Result<Drawing, Error> {
    let mut budget = Budget::new(settings.max_steps);
    let first = Counted::All.of(written);
    let drawing = draw(&first, &mut budget);
    if drawing.is_ok() || first.edges.len() == written.edges.len() {
        return drawing;
    }
    let mut lines = first.edges.len();
    for diagram in Counted::EACH.iter().skip(1).map(|counted| counted.of(written)) {
        if diagram.edges.len() > lines {
            lines = diagram.edges.len();
            if let Ok(drawing) = draw(&diagram, &mut budget) {
                return Ok(drawing);
            }
        }
    }
    drawing
}

/// `written` as `drawing` shows it: its repeats counted, or a line for some or each of them.
#[cfg(any(test, feature = "measure"))]
pub(super) fn as_drawn(written: &Diagram, drawing: &Drawing) -> Diagram {
    let mut each = Counted::EACH.iter().map(|counted| counted.of(written));
    each.find(|diagram| diagram.edges.len() == drawing.routes.len()).unwrap_or_else(|| written.clone())
}

fn repeated(edge: &Edge, times: usize) -> Edge {
    if times == 1 {
        return edge.clone();
    }
    let label = match &edge.label {
        Some(label) => label.followed_by(&after_a_text(times)),
        None => Label::whole_line(&alone(times)),
    };
    Edge { label: Some(label), times, ..edge.clone() }
}

fn alone(times: usize) -> String {
    format!("×{times}")
}

fn after_a_text(times: usize) -> String {
    format!(" {}", alone(times))
}

/// Whether the label of `edge` is the count of the edges it stands for and no text.
pub(super) fn shows_only_its_count(edge: &Edge) -> bool {
    edge.times > 1 && edge.label.as_ref().is_some_and(|label| label.lines == [alone(edge.times)])
}

/// The count that ends the label of `edge`, which stands for several, with the space between it and the text before it.
pub(super) fn count_of(edge: &Edge) -> String {
    if shows_only_its_count(edge) { alone(edge.times) } else { after_a_text(edge.times) }
}

/// The label of `edge` wrapped again as `wrap` says, its count kept on the last line of its text.
pub(super) fn rewrapped(edge: &Edge, wrap: Wrap) -> Option<Label> {
    let label = edge.label.as_ref()?;
    if edge.times == 1 || shows_only_its_count(edge) {
        return Some(label.rewrapped(wrap));
    }
    let count = after_a_text(edge.times);
    Some(label.without_end(count.len()).rewrapped(wrap).followed_by(&count))
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::graph::measure::rows;
    use crate::graph::{climb, layout, measured, render, unfolded};
    use crate::settings::LongWords;
    use crate::{Paint, Role, architecture, class, er, flowchart, requirement, state};

    fn drawing(diagram: &Diagram) -> Vec<String> {
        assert_eq!(measured(diagram, 80).unwrap().violations, Vec::<String>::new());
        rows(&render(diagram, Settings::new(80)).unwrap().canvas).iter().map(|row| row.trim_end().to_owned()).collect()
    }

    fn flowchart_rows(source: &str) -> Vec<String> {
        drawing(&flowchart::read_source(source).unwrap())
    }

    fn times(source: &str) -> Vec<usize> {
        Counted::All.of(&flowchart::read_source(source).unwrap()).edges.iter().map(|edge| edge.times).collect()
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

        assert!(matches!(render(&Counted::All.of(&diagram), Settings::new(80)), Err(Error::Unroutable { .. })));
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
        assert_eq!(times("flowchart LR\n  A -->|go| B\n  A -->|stop| B\n  A --> B"), [1, 1, 1]);
        assert_eq!(times("flowchart LR\n  A -->|go| B\n  A -->|<b>go</b>| B"), [1, 1]);
        assert_eq!(times("flowchart LR\n  A -->|go| B\n  A -->|go| B\n  linkStyle 1 color:red"), [1, 1]);
    }

    #[test]
    fn edges_told_apart_by_what_no_reader_sees_are_counted() {
        assert_eq!(times("flowchart LR\n  A --> B\n  A ----> B\n  A --> B\n  linkStyle 2 color:red"), [3]);
    }

    #[test]
    fn a_count_stands_in_the_place_of_the_first_of_its_edges() {
        let counted = Counted::All.of(&flowchart::read_source("flowchart LR\n  A --> B\n  B --> C\n  A -->|go| B\n  A --> B").unwrap());

        let edges: Vec<(&str, usize)> = counted.edges.iter().map(|edge| (counted.name(edge.to), edge.times)).collect();
        assert_eq!(edges, [("B", 2), ("C", 1), ("B", 1)]);
    }

    #[test]
    fn relations_with_the_same_texts_at_their_ends_are_counted() {
        let relations = |source: &str| Counted::All.of(&class::read_source(source).unwrap()).edges.len();

        assert_eq!(relations("classDiagram\n  A \"1\" --> \"*\" B : has\n  A \"1\" --> \"*\" B : has"), 1);
        assert_eq!(relations("classDiagram\n  A \"1\" --> \"*\" B : has\n  A \"1\" --> \"2\" B : has"), 2);
    }

    #[test]
    fn a_count_follows_the_label_its_edges_share() {
        assert_eq!(
            flowchart_rows("flowchart LR\n  A -->|read| B\n  A -->|read| B"),
            ["┌───┐            ┌───┐", "│ A ├──read ×2──►│ B │", "└───┘            └───┘"]
        );
        assert_eq!(
            flowchart_rows("flowchart TB\n  A -->|read| B\n  A -->|read| B\n  A -->|write| B"),
            [
                "       ┌───┐",
                "       │ A │",
                "       └┬─┬┘",
                "        │ │",
                "read ×2 │ │ write",
                "        ▼ ▼",
                "       ┌───┐",
                "       │ B │",
                "       └───┘"
            ]
        );
    }

    #[test]
    fn a_loop_s_label_on_lines_takes_the_count_after_its_last() {
        let label = "heartbeat every five seconds and then some more";
        let source = format!("stateDiagram-v2\n  R --> R : {label}\n  R --> R : {label}");

        assert_eq!(
            drawing(&state::read_source(&source).unwrap()),
            ["┌───┐", "│   ├──┐ heartbeat every five seconds", "│ R │  │ and then some more ×2", "│   │◄─┘", "└───┘"]
        );
    }

    #[test]
    fn a_label_too_long_to_show_whole_is_cut_before_its_count() {
        let long = "x".repeat(80);
        let source = format!("flowchart LR\n  A -->|{long}| B\n  A -->|{long}| B");
        let rows = rows(&render(&flowchart::read_source(&source).unwrap(), Settings::new(120)).unwrap().canvas);

        assert!(rows.iter().any(|row| row.contains(&format!("{}⋯ ×2", "x".repeat(59)))), "{rows:#?}");
    }

    #[test]
    fn relations_of_one_entity_or_requirement_are_counted_by_what_they_draw() {
        let er = "erDiagram\n  A ||--o{ B : has\n  A ||--o{ B : has\n  A ||--|{ B : has";
        let requirement = "requirementDiagram\n  element a {\n  }\n  element b {\n  }\n  a - contains -> b\n  a - contains -> b";

        assert!(drawing(&er::read_source(er).unwrap()).iter().any(|row| row.trim() == "has ×2 │ │ has"));
        assert!(drawing(&requirement::read_source(requirement).unwrap()).iter().any(|row| row.trim() == "<<contains>> ×2"));
    }

    #[test]
    fn a_count_keeps_the_paint_of_its_line_and_a_label_its_own() {
        let source = "flowchart LR\n  A -->|go| B\n  A -->|go| B\n  linkStyle default stroke:#ff0000,color:#00ff00";
        let drawing = render(&flowchart::read_source(source).unwrap(), Settings::new(80)).unwrap();
        let runs: Vec<_> = drawing.canvas.rows(GlyphSet::Unicode).flatten().collect();
        let paint = |text: &str| runs.iter().find(|run| run.text.contains(text)).unwrap().role;

        assert_eq!(paint("×2"), Paint { colour: Some(Rgb::new(255, 0, 0)), ..Role::Edge.into() });
        assert_eq!(paint("go"), Paint { colour: Some(Rgb::new(0, 255, 0)), ..Role::Label.into() });
    }

    #[test]
    fn labels_are_counted_no_more_where_only_that_leaves_an_edge_no_path() {
        let diagram = flowchart::read_source("flowchart LR\n  A -->|go| B\n  A -->|go| B\n  A --> B\n  A --> B").unwrap();
        let refused = Error::Unroutable { from: "A".to_owned(), to: "B".to_owned() };
        let drawing = drawn(&diagram, Settings::new(80), |diagram, budget| match diagram.edges.len() {
            2 => Err(refused.clone()),
            _ => climb(diagram, &unfolded(Wrap::wide(LongWords::Break)), &layout::place, 80, budget),
        });

        assert_eq!(drawing.unwrap().routes.len(), 3);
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

        let counted = Counted::All.of(&Diagram { edges, ..diagram });

        assert_eq!(counted.edges.iter().map(|edge| edge.times).collect::<Vec<_>>(), [100_000, 100_000]);
    }
}
