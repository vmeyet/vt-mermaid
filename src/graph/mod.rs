//! Graphs (flowcharts, state, class and ER diagrams laid out in layers, block diagrams placed by their source): edges
//! routed on the grid, then drawn.

mod budget;
pub(crate) mod diagram;
mod draw;
mod edge_label;
mod layout;
#[cfg(any(test, feature = "measure"))]
pub(crate) mod measure;
mod port;
mod route;
pub(crate) mod shape;

use vt_canvas::{Canvas, Rect};

use crate::Paint;
use crate::error::{Error, MAX_AREA, MAX_EDGES, MAX_NODES, MAX_SOURCE_BYTES};
use crate::label::Wrap;
use crate::settings::Settings;
use budget::Budget;
use diagram::Diagram;
pub(crate) use layout::{Extent, Fit, GROUP_PADDING, MARGIN, Placement, frame_padding, framed_width, tips, to_cells};
use route::Route;

/// A drawn graph and where each part went, in canvas cells.
#[derive(Debug, Clone)]
#[cfg_attr(not(any(test, feature = "measure")), expect(dead_code, reason = "the parts are read by the measures"))]
pub(crate) struct Drawing {
    pub(crate) canvas: Canvas<Paint>,
    pub(crate) nodes: Vec<Rect>,
    pub(crate) groups: Vec<Rect>,
    routes: Vec<Route>,
    labels: Vec<Option<Rect>>,
    /// How the nodes' text was cut into lines to fit.
    pub(crate) wrap: Wrap,
}

/// Longest source, most nodes and most edges a graph's parser reads before it refuses the diagram; what each kind
/// counts as a node and an edge is its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Limits {
    pub(crate) bytes: usize,
    pub(crate) nodes: usize,
    pub(crate) edges: usize,
}

impl Limits {
    /// What `render` draws.
    pub(crate) const DRAWN: Self = Self { bytes: MAX_SOURCE_BYTES, nodes: MAX_NODES, edges: MAX_EDGES };
}

/// A graph whose source places its blocks itself, as a block diagram's grid does: no layers to work out.
pub(crate) struct Placed {
    pub(crate) diagram: Diagram,
    pub(crate) place: Box<Place>,
}

/// Where the blocks of a diagram go, its labels cut as it is handed, as roomy as the fit says.
pub(crate) type Place = dyn Fn(&Diagram, Fit) -> Placement;

/// How much a flowchart, a state, a class, an ER, a block or an architecture diagram holds once read, counted as its
/// limits count.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// What counts towards [`MAX_NODES`].
    pub nodes: usize,
    /// What counts towards [`MAX_EDGES`].
    pub edges: usize,
}

/// Columns a node's label is wrapped at when the flowchart is too wide as written, before any rank is folded.
const NARROW: usize = 20;
const NARROWEST: usize = 14;
/// Columns a folded layout gets, in eighths of the width allowed; with labels at their narrowest; then a packed one.
const FOLDED: [i32; 5] = [8, 7, 6, 5, 4];
const FOLDED_NARROWEST: [i32; 7] = [8, 7, 6, 5, 4, 3, 2];
const PACKED: [i32; 3] = [8, 6, 4];
/// Laying out a placement takes about as long as a path search taking a step for every this many cells it covers.
const CELLS_PER_STEP: usize = 2;
/// Placements an edge may be left without a path in before the ladder stops: past that, the edge is walled in
/// whatever the placement.
const UNROUTABLE_TRIES: usize = 2;

/// Draws `written` in the first form that fits the width and whose edges find a path: laid out loose, then tight,
/// then tight with its labels wrapped narrower, then with its wide ranks folded narrower and narrower, the labels
/// wide then at their narrowest, then packed without room for the links passing a rank; each time as written, then
/// turned upright when it flows sideways; stopped once one edge found no path in [`UNROUTABLE_TRIES`] placements, or
/// the layouts and searches spent the steps `settings` allow.
pub(crate) fn render(written: &Diagram, settings: Settings) -> Result<Drawing, Error> {
    let max_width = settings.max_width;
    let wide = Wrap::wide(settings.long_words);
    let columns = |eighths: i32| i32::from(max_width) * eighths / 8;
    let folded = FOLDED.map(|eighths| Fit::Folded { columns: columns(eighths) });
    let folded_narrowest = FOLDED_NARROWEST.map(|eighths| Fit::Folded { columns: columns(eighths) });
    let packed = PACKED.map(|eighths| Fit::Packed { columns: columns(eighths) });
    let [loose, narrow, narrowest] = unfolded(wide);
    let ladder = [loose, narrow, narrowest, (wide, &folded), (wide.narrowed(NARROWEST), &folded_narrowest), (wide, &packed)];
    climb(written, &ladder, &layout::place, settings)
}

/// Draws a graph whose source places its blocks as [`render`] does, up to labels wrapped at their narrowest: there
/// are no ranks to fold.
pub(crate) fn render_placed(placed: &Placed, settings: Settings) -> Result<Drawing, Error> {
    climb(&placed.diagram, &unfolded(Wrap::wide(settings.long_words)), &*placed.place, settings)
}

/// The rungs of the ladder before any rank is folded: loose, then tight, then tight with labels wrapped narrower.
fn unfolded(wide: Wrap) -> [(Wrap, &'static [Fit]); 3] {
    [(wide, &[Fit::Loose, Fit::Tight]), (wide.narrowed(NARROW), &[Fit::Tight]), (wide.narrowed(NARROWEST), &[Fit::Tight])]
}

/// A placement of the diagram a rung of the ladder lays out, told apart by its wrap and whether it flows sideways.
#[derive(Debug, PartialEq, Eq)]
struct Attempt {
    wrap: Wrap,
    sideways: bool,
    placement: Placement,
}

/// Draws `written` placed by `place` at each rung of `ladder` in turn, until one fits and routes; a placement met
/// again takes its layout's steps and comes to the error it came to before, without being routed again.
fn climb(written: &Diagram, ladder: &[(Wrap, &[Fit])], place: &Place, settings: Settings) -> Result<Drawing, Error> {
    let max_width = settings.max_width;
    let mut budget = Budget::new(settings.max_steps);
    let mut unroutable = Vec::new();
    let mut failed: Vec<(Attempt, Error)> = Vec::new();
    let mut drawing = Err(Error::TooWide { width: usize::MAX, max_width: usize::from(max_width) });
    for &(wrap, fits) in ladder {
        if !may_fit_tighter(&drawing, &unroutable) {
            break;
        }
        let wrapped = written.wrapped(wrap);
        let turned = wrapped.flows_sideways().then(|| wrapped.turned_upright());
        for (diagram, fit) in fits.iter().flat_map(|fit| std::iter::once(&wrapped).chain(&turned).map(move |diagram| (diagram, *fit))) {
            if !may_fit_tighter(&drawing, &unroutable) {
                break;
            }
            let attempt = Attempt { wrap, sideways: diagram.flows_sideways(), placement: place(diagram, fit) };
            let earlier = failed.iter().find_map(|(tried, error)| (*tried == attempt).then(|| error.clone()));
            drawing = match earlier {
                Some(error) => laid_out(&attempt.placement, max_width, &mut budget).and(Err(error)),
                None => drawn(diagram, attempt.placement.clone(), max_width, &mut budget),
            };
            if let Err(error @ Error::Unroutable { .. }) = &drawing {
                unroutable.push(error.clone());
            }
            if let Err(error) = &drawing {
                failed.push((attempt, error.clone()));
            }
        }
    }
    drawing
}

/// A drawing too wide may come out with the blocks placed another way, and so may one whose blocks leave an edge no
/// path, unless that edge found none in [`UNROUTABLE_TRIES`] placements already.
fn may_fit_tighter(drawing: &Result<Drawing, Error>, unroutable: &[Error]) -> bool {
    match drawing {
        Err(Error::TooWide { .. }) => true,
        Err(error @ Error::Unroutable { .. }) => unroutable.iter().filter(|earlier| *earlier == error).count() < UNROUTABLE_TRIES,
        _ => false,
    }
}

/// Draws `written` as [`render`] does, then measures the drawing.
#[cfg(any(test, feature = "measure"))]
pub(crate) fn measured(written: &Diagram, max_width: u16) -> Result<measure::Measures, Error> {
    measure_drawn(written, render(written, Settings::new(max_width)))
}

/// Draws `placed` as [`render_placed`] does, then measures the drawing.
#[cfg(any(test, feature = "measure"))]
pub(crate) fn measured_placed(placed: &Placed, max_width: u16) -> Result<measure::Measures, Error> {
    measure_drawn(&placed.diagram, render_placed(placed, Settings::new(max_width)))
}

#[cfg(any(test, feature = "measure"))]
fn measure_drawn(written: &Diagram, drawing: Result<Drawing, Error>) -> Result<measure::Measures, Error> {
    let drawing = drawing?;
    Ok(measure::measures(&written.wrapped(drawing.wrap), &drawing))
}

/// Routes and draws `placement`, refused before it takes a step when its blocks are too wide or too large.
fn drawn(diagram: &Diagram, placement: Placement, max_width: u16, budget: &mut Budget) -> Result<Drawing, Error> {
    laid_out(&placement, max_width, budget)?;
    let routed = route::route(diagram, &placement, budget)?;
    let labels = edge_label::place(diagram, &routed.routes, &routed.grid, &placement.labels);
    let end_labels = edge_label::place_ends(diagram, &routed.routes, &routed.grid, &labels);
    let parts = draw::Parts {
        nodes: placement.nodes,
        groups: placement.groups,
        titles: routed.titles,
        dividers: placement.dividers,
        routes: routed.routes,
        labels,
        end_labels,
    };
    draw::draw(diagram, parts, max_width)
}

/// Refuses `placement` when its blocks are too wide or too large, else takes the steps laying it out took.
fn laid_out(placement: &Placement, max_width: u16, budget: &mut Budget) -> Result<(), Error> {
    check_width(placement, max_width)?;
    check_area(usize::from(placement.size.width), usize::from(placement.size.height))?;
    spend_layout(placement, budget)
}

/// Takes the steps laying out `placement` took out of `budget`: the layout is counted after the fact, as the limits
/// bound it on their own.
fn spend_layout(placement: &Placement, budget: &mut Budget) -> Result<(), Error> {
    budget.spend(usize::from(placement.size.width) * usize::from(placement.size.height) / CELLS_PER_STEP + placement.steps)
}

/// Blocks wider than allowed are refused before their edges are routed: routes only add to the width.
fn check_width(placement: &Placement, max_width: u16) -> Result<(), Error> {
    let width = placement.size.width.saturating_sub(2 * MARGIN);
    if width > max_width { Err(Error::TooWide { width: usize::from(width), max_width: usize::from(max_width) }) } else { Ok(()) }
}

fn check_area(width: usize, height: usize) -> Result<(), Error> {
    if width * height > MAX_AREA { Err(Error::TooLarge { width, height, max_cells: MAX_AREA }) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use vt_canvas::Direction;

    use super::measure::rows;
    use super::*;
    use crate::error::MAX_STEPS;
    use crate::flowchart::{self, render};
    use crate::graph::diagram::{Layout, Sides};
    use crate::label::Label;
    use crate::markup::Markup;
    use crate::settings::LongWords;

    /// Wide enough for every flowchart here.
    const WIDTH: u16 = 400;

    fn render_with(source: &str, settings: Settings) -> Result<Drawing, Error> {
        super::render(&flowchart::read_source(source)?, settings)
    }

    #[test]
    fn a_drawing_at_the_area_limit_is_accepted() {
        assert_eq!(check_area(MAX_AREA / 100, 100), Ok(()));
    }

    #[test]
    fn a_drawing_over_the_area_limit_is_refused() {
        assert_eq!(
            check_area(MAX_AREA / 100 + 1, 100),
            Err(Error::TooLarge { width: MAX_AREA / 100 + 1, height: 100, max_cells: MAX_AREA })
        );
    }

    #[test]
    fn a_placement_too_wide_is_refused_without_taking_a_step() {
        let diagram = flowchart::read_source("flowchart LR\n  A[First step] --> B[Second step] --> C[Third step]").unwrap();
        let placement = layout::place(&diagram, Fit::Loose);
        let mut budget = Budget::new(1);

        let drawn = drawn(&diagram, placement, 20, &mut budget);

        assert!(matches!(drawn, Err(Error::TooWide { .. })), "{drawn:?}");
        assert_eq!(budget.spend(1), Ok(()));
    }

    #[test]
    fn a_sideways_flowchart_too_wide_is_turned_upright() {
        let source = "flowchart LR\n  A[First step] --> B[Second step] --> C[Third step]";

        let sideways = render(source, WIDTH).unwrap();
        let turned = render(source, 20).unwrap();

        assert_eq!(rows(&sideways.canvas).len(), 3);
        assert!(rows(&turned.canvas).len() > 9);
    }

    #[test]
    fn a_group_flowing_sideways_too_wide_is_turned_upright() {
        let source = "flowchart TB\n  subgraph Steps\n    direction LR\n    A[First step] --> B[Second step] --> C[Third step]\n  end";

        let sideways = render(source, WIDTH).unwrap();
        let turned = render(source, 30).unwrap();

        assert_eq!(rows(&sideways.canvas).len(), 7);
        assert!(rows(&turned.canvas).len() > 13);
    }

    #[test]
    fn a_flowchart_flowing_left_too_wide_is_turned_bottom_up() {
        let turned = render("flowchart RL\n  A[First step] --> B[Second step] --> C[Third step]", 20).unwrap();

        let lines = rows(&turned.canvas);
        let row_of = |text: &str| lines.iter().position(|line| line.contains(text));
        assert!(row_of("First") > row_of("Second") && row_of("Second") > row_of("Third"), "{lines:#?}");
    }

    #[test]
    fn a_rank_too_wide_is_folded_and_its_edges_share_a_trunk() {
        let source = "flowchart TB\n  A[Start] --> B[First option] & C[Second option] & D[Third option]";

        let one_row = render(source, WIDTH).unwrap();
        let folded = render(source, 40).unwrap();

        assert_eq!(rows(&one_row.canvas).len(), 9);
        assert_eq!(
            rows(&folded.canvas),
            [
                "                      ┌───────┐    ",
                "                      │ Start │    ",
                "                      └───┬───┘    ",
                "                          │        ",
                "       ┌─────────┬────────┤        ",
                "       ▾         │        ▾        ",
                "┌──────────────┐ │┌───────────────┐",
                "│ First option │ ││ Second option │",
                "└──────────────┘ │└───────────────┘",
                "                 │                 ",
                "                 │                 ",
                "                 ▾                 ",
                "              ┌──────────────┐     ",
                "              │ Third option │     ",
                "              └──────────────┘     ",
            ]
        );
    }

    #[test]
    fn a_fold_moves_blocks_joined_to_each_other_whole_to_the_next_row() {
        let folded = render("flowchart TB\n  A --> B\n  C --> D\n  E --> F", 16).unwrap();

        assert_eq!(
            rows(&folded.canvas),
            [
                "┌───┐  ┌───┐",
                "│ A │  │ C │",
                "└─┬─┘  └─┬─┘",
                "  │      │  ",
                "  │      │  ",
                "  ▾      ▾  ",
                "┌───┐  ┌───┐",
                "│ B │  │ D │",
                "└───┘  └───┘",
                "            ",
                "            ",
                "            ",
                "┌───┐       ",
                "│ E │       ",
                "└─┬─┘       ",
                "  │         ",
                "  │         ",
                "  ▾         ",
                "┌───┐       ",
                "│ F │       ",
                "└───┘       ",
            ]
        );
    }

    #[test]
    fn a_folded_drawing_still_too_wide_is_folded_narrower() {
        let source = "flowchart TB\n  A[Start] --> B[First option] & C[Second option] & D[Third option]";

        let two_in_a_row = render(source, 37).unwrap();
        let one_in_a_row = render(source, 36).unwrap();

        let size = |drawing: &Drawing| (rows(&drawing.canvas)[0].chars().count(), rows(&drawing.canvas).len());
        assert_eq!(size(&two_in_a_row), (35, 15));
        assert_eq!(size(&one_in_a_row), (22, 21));
    }

    #[test]
    fn a_flowchart_too_dense_to_fold_is_packed_without_room_for_its_links() {
        let source = include_str!("../../corpus/flowchart/e2e--platform-dev-diagrams-layout-tests-project-sox2.mmd");
        let diagram = flowchart::read_source(source).unwrap();

        let folded = drawn(&diagram, layout::place(&diagram, Fit::Folded { columns: 40 }), 80, &mut Budget::new(MAX_STEPS));
        let packed = render(source, 80);

        assert!(matches!(folded, Err(Error::TooWide { .. })), "{:?}", folded.map(|drawing| rows(&drawing.canvas)));
        assert!(packed.is_ok());
    }

    #[test]
    fn a_flowchart_too_wide_wraps_its_labels_narrower_before_it_folds() {
        let source = include_str!("../../corpus/flowchart/e2e--platform-dev-diagrams-layout-tests-life-choices.mmd");
        let diagram = flowchart::read_source(source).unwrap();

        let wide = drawn(&diagram, layout::place(&diagram, Fit::Tight), 100, &mut Budget::new(MAX_STEPS));
        let narrowed = render(source, 100).unwrap();

        assert!(matches!(wide, Err(Error::TooWide { .. })));
        assert_eq!(narrowed.wrap.columns, NARROWEST);
        assert!(rows(&narrowed.canvas).len() < 60 && flowchart::measure(source, 100).unwrap().crossings < 2);
    }

    #[test]
    fn only_a_drawing_too_wide_or_with_an_edge_without_a_path_is_tried_tighter() {
        let no_path = Error::Unroutable { from: "A".to_owned(), to: "B".to_owned() };

        assert!(may_fit_tighter(&Err(Error::TooWide { width: 90, max_width: 80 }), &[]));
        assert!(may_fit_tighter(&Err(no_path.clone()), &[no_path]));
        assert!(!may_fit_tighter(&Err(Error::TooLarge { width: 60, height: 5_000, max_cells: MAX_AREA }), &[]));
        assert!(!may_fit_tighter(&Err(Error::TooComplex), &[]));
        assert!(!may_fit_tighter(&render("flowchart LR\n  A --> B", WIDTH), &[]));
    }

    #[test]
    fn an_edge_without_a_path_in_two_placements_stops_the_ladder() {
        let no_path = Error::Unroutable { from: "A".to_owned(), to: "B".to_owned() };
        let other = Error::Unroutable { from: "A".to_owned(), to: "C".to_owned() };

        assert!(may_fit_tighter(&Err(no_path.clone()), &[no_path.clone(), other]));
        assert!(!may_fit_tighter(&Err(no_path.clone()), &[no_path.clone(), no_path]));
    }

    #[test]
    fn a_long_word_is_broken_over_lines_unless_the_settings_cut_it() {
        let source = "flowchart LR\n  A[see state-diagram-new-arrow-florbs-and-more now]";

        let broken = render(source, WIDTH).unwrap();
        let cut = render_with(source, Settings::new(WIDTH).long_words(LongWords::Cut)).unwrap();

        assert_eq!(rows(&broken.canvas)[1..3], ["│ see state-diagram-new-arrow- │", "│     florbs-and-more now      │"]);
        assert_eq!(
            rows(&cut.canvas)[1..4],
            ["│              see               │", "│ state-diagram-new-arrow-florb⋯ │", "│              now               │"]
        );
    }

    #[test]
    fn laying_a_placement_out_takes_a_step_for_every_two_cells_it_covers() {
        let diagram = flowchart::read_source("flowchart LR\n  A").unwrap();
        let placement = layout::place(&diagram, Fit::Tight);
        let steps = usize::from(placement.size.width) * usize::from(placement.size.height) / 2;

        assert!(spend_layout(&placement, &mut Budget::new(steps)).is_ok());
        assert_eq!(spend_layout(&placement, &mut Budget::new(steps - 1)), Err(Error::TooComplex));
    }

    #[test]
    fn laying_a_placement_out_also_takes_the_steps_ordering_its_layers_took() {
        let diagram = flowchart::read_source("flowchart LR\n  A").unwrap();
        let placement = Placement { steps: 10, ..layout::place(&diagram, Fit::Tight) };
        let steps = usize::from(placement.size.width) * usize::from(placement.size.height) / 2 + 10;

        assert!(spend_layout(&placement, &mut Budget::new(steps)).is_ok());
        assert_eq!(spend_layout(&placement, &mut Budget::new(steps - 1)), Err(Error::TooComplex));
    }

    /// At 100 columns, folded at three and at two eighths of the width, the diagram is placed the same way, too wide
    /// once routed; packed, it is drawn. Routing the same placement twice took over a million steps.
    #[test]
    fn a_placement_met_again_on_the_ladder_is_not_routed_again() {
        let source =
            include_str!("../../corpus/flowchart/e2e--platform-dev-diagrams-tmp-v12-0-0-faulty-diags-elk-legacy-preset-regression.mmd");

        assert!(render_with(source, Settings::new(100).max_steps(750_000)).is_ok());
    }

    #[test]
    fn a_graph_taking_more_steps_than_the_settings_allow_is_too_complex() {
        let source = "flowchart LR\n  A --> B --> C\n  A --> C";
        let drawn_within = |steps| render_with(source, Settings::new(WIDTH).max_steps(steps));

        assert!(drawn_within(MAX_STEPS).is_ok());
        assert!(matches!(drawn_within(100), Err(Error::TooComplex)));
    }

    #[test]
    fn a_drawing_wider_than_allowed_is_refused() {
        let source = "flowchart LR\n  A[One-word-too-long-to-wrap] --> B[A long second label]";

        assert!(matches!(render(source, 20), Err(Error::TooWide { max_width: 20, .. })));
    }

    #[test]
    fn a_graph_on_a_grid_draws_each_edge_through_the_sides_it_names() {
        let mut diagram = flowchart::read_source("flowchart TB\n  A --> B\n  A -->|go| C").unwrap();
        diagram.layout = Layout::Grid;
        diagram.edges[0].sides = Some(Sides { from: Direction::Right, to: Direction::Left });
        diagram.edges[1].sides = Some(Sides { from: Direction::Down, to: Direction::Up });

        let drawing = super::render(&diagram, Settings::new(WIDTH)).unwrap();

        let rows = rows(&drawing.canvas);
        assert_eq!(rows[1], "│ A ├───────▸│ B │");
        assert_eq!(rows[3..6], ["  │               ", " go               ", "  ▾               "]);
    }

    #[test]
    fn the_texts_at_an_edge_s_ends_stand_beside_it_next_to_each_node() {
        let mut diagram = flowchart::read_source("flowchart TB\n  A[Customer] --> B[Ticket]").unwrap();
        diagram.edges[0].start_label = Some(Label::single_line("1", Markup::None));
        diagram.edges[0].end_label = Some(Label::single_line("0..*", Markup::None));

        let drawing = super::render(&diagram, Settings::new(WIDTH)).unwrap();

        assert_eq!(
            rows(&drawing.canvas),
            [
                "┌──────────┐",
                "│ Customer │",
                "└────┬─────┘",
                "     │ 1    ",
                "     │      ",
                "     ▾ 0..* ",
                " ┌────────┐ ",
                " │ Ticket │ ",
                " └────────┘ ",
            ]
        );
    }
}
