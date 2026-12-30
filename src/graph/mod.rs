//! Graphs (flowcharts, state, class, ER and requirement diagrams laid out in layers, block diagrams placed by their
//! source): edges routed on the grid, then drawn.

mod budget;
pub(crate) mod containment;
pub(crate) mod diagram;
mod draw;
mod edge_label;
mod layout;
#[cfg(any(test, feature = "measure"))]
pub(crate) mod measure;
mod port;
mod repeat;
mod route;
pub(crate) mod shape;

use std::collections::BTreeSet;
use std::rc::Rc;

use vt_canvas::{Canvas, Point, Rect};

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

/// How much a diagram drawn as a graph holds once read, counted as its limits count.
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
/// Steps the packed placement a folded drawing is weighed against may take, for each step the climb took to the
/// folded one: a packed placement routes slower, its links going round the blocks.
const PACKED_STEPS: usize = 2;

/// Draws `written` in the first form that fits the width and whose edges find a path: laid out loose, then tight,
/// then tight with its labels wrapped narrower, then with its wide ranks folded narrower and narrower, the labels
/// wide then at their narrowest, then packed without room for the links passing a rank; each time as written, then
/// turned upright when it flows sideways; a folded drawing whose edges cross gives way to a packed one crossing
/// fewer; stopped once one edge found no path in [`UNROUTABLE_TRIES`] placements, or the layouts and searches spent the
/// steps `settings` allow.
pub(crate) fn render(written: &Diagram, settings: Settings) -> Result<Drawing, Error> {
    let max_width = settings.max_width;
    let wide = Wrap::wide(settings.long_words);
    let columns = |eighths: i32| i32::from(max_width) * eighths / 8;
    let folded = FOLDED.map(|eighths| Fit::Folded { columns: columns(eighths) });
    let folded_narrowest = FOLDED_NARROWEST.map(|eighths| Fit::Folded { columns: columns(eighths) });
    let packed = PACKED.map(|eighths| Fit::Packed { columns: columns(eighths) });
    let [loose, narrow, narrowest] = unfolded(wide);
    let ladder = [loose, narrow, narrowest, (wide, &folded), (wide.narrowed(NARROWEST), &folded_narrowest), (wide, &packed)];
    repeat::drawn(written, settings, |diagram, budget| climb(diagram, &ladder, &layout::place, max_width, budget))
}

/// Draws a graph whose source places its blocks as [`render`] does, up to labels wrapped at their narrowest: there
/// are no ranks to fold.
pub(crate) fn render_placed(placed: &Placed, settings: Settings) -> Result<Drawing, Error> {
    let ladder = unfolded(Wrap::wide(settings.long_words));
    repeat::drawn(&placed.diagram, settings, |diagram, budget| climb(diagram, &ladder, &*placed.place, settings.max_width, budget))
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

/// The diagram as a rung of the ladder lays it out: its labels wrapped, turned upright or not, and how roomy.
struct Form {
    wrap: Wrap,
    diagram: Rc<Diagram>,
    fit: Fit,
}

impl Form {
    fn attempt(&self, place: &Place) -> Attempt {
        Attempt { wrap: self.wrap, sideways: self.diagram.flows_sideways(), placement: self.placement(place) }
    }

    fn placement(&self, place: &Place) -> Placement {
        place(&self.diagram, self.fit)
    }
}

/// Each form of `written` the ladder lays out, in its order: each rung's fits, as written then turned upright when it
/// flows sideways.
fn forms<'a>(written: &'a Diagram, ladder: &'a [(Wrap, &'a [Fit])]) -> impl Iterator<Item = Form> + 'a {
    ladder.iter().flat_map(move |&(wrap, fits)| {
        let wrapped = Rc::new(written.wrapped(wrap));
        let turned = wrapped.flows_sideways().then(|| Rc::new(wrapped.turned_upright()));
        let diagrams: Vec<Rc<Diagram>> = std::iter::once(wrapped).chain(turned).collect();
        fits.iter().flat_map(move |&fit| diagrams.clone().into_iter().map(move |diagram| Form { wrap, diagram, fit }))
    })
}

/// Draws `written` placed by `place` at each rung of `ladder` in turn, until one fits and routes; a placement met
/// again takes its layout's steps and comes to the error it came to before, without being routed again. A folded
/// drawing whose edges cross is then weighed against a packed one.
fn climb(written: &Diagram, ladder: &[(Wrap, &[Fit])], place: &Place, max_width: u16, budget: &mut Budget) -> Result<Drawing, Error> {
    let mut climb = Climb { max_width, budget, unroutable: Vec::new(), failed: Vec::new() };
    let mut forms = forms(written, ladder);
    let mut drawing = Err(Error::TooWide { width: usize::MAX, max_width: usize::from(max_width) });
    while may_fit_tighter(&drawing, &climb.unroutable) {
        let Some(form) = forms.next() else { break };
        drawing = climb.draw(&form, place);
        if matches!(form.fit, Fit::Folded { .. }) && drawing.is_ok() {
            let packed = forms.filter(|form| matches!(form.fit, Fit::Packed { .. }));
            return drawing.map(|folded| climb.fewer_crossings(folded, packed, place));
        }
    }
    drawing
}

/// What the placements of one climb share: the steps left, the edges left without a path, and the placements that
/// failed with their error.
struct Climb<'a> {
    max_width: u16,
    budget: &'a mut Budget,
    unroutable: Vec<Error>,
    failed: Vec<(Attempt, Error)>,
}

impl Climb<'_> {
    /// Routes and draws `form` placed by `place`, or comes to the error the same placement came to before.
    fn draw(&mut self, form: &Form, place: &Place) -> Result<Drawing, Error> {
        let attempt = form.attempt(place);
        let earlier = self.failed.iter().find_map(|(tried, error)| (*tried == attempt).then(|| error.clone()));
        let drawing = match earlier {
            Some(error) => laid_out(&attempt.placement, self.max_width, self.budget).and(Err(error)),
            None => drawn(&form.diagram, &attempt.placement, self.max_width, self.budget),
        };
        if let Err(error @ Error::Unroutable { .. }) = &drawing {
            self.unroutable.push(error.clone());
        }
        if let Err(error) = &drawing {
            self.failed.push((attempt, error.clone()));
        }
        drawing
    }

    /// `folded`, unless its edges cross and the first of the `packed` forms that fits draws with fewer crossings, or
    /// as many on fewer rows, within [`PACKED_STEPS`] times the steps the climb took: a fold cuts ranks until the
    /// drawing fits, often deeper than packing, which keeps them whole and only drops the room for the links passing
    /// them.
    fn fewer_crossings(&mut self, folded: Drawing, packed: impl Iterator<Item = Form>, place: &Place) -> Drawing {
        let folded_weight = Weight::of(&folded);
        if folded_weight.crossings == 0 {
            return folded;
        }
        self.budget.keep_times_spent(PACKED_STEPS);
        for form in packed {
            let placement = form.placement(place);
            match laid_out(&placement, self.max_width, self.budget) {
                Ok(()) => {
                    return match routed(&form.diagram, &placement, self.max_width, self.budget) {
                        Ok(drawing) if Weight::of(&drawing) < folded_weight => drawing,
                        _ => folded,
                    };
                }
                Err(Error::TooWide { .. }) => {}
                Err(_) => break,
            }
        }
        folded
    }
}

/// What a drawing is weighed by against another, the lightest best: its edge crossings, then its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Weight {
    crossings: usize,
    rows: u16,
}

impl Weight {
    fn of(drawing: &Drawing) -> Self {
        Self { crossings: route::crossings(&drawing.routes), rows: drawing.canvas.height() }
    }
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
#[cfg(feature = "measure")]
pub(crate) fn measured_placed(placed: &Placed, max_width: u16) -> Result<measure::Measures, Error> {
    measure_drawn(&placed.diagram, render_placed(placed, Settings::new(max_width)))
}

#[cfg(any(test, feature = "measure"))]
fn measure_drawn(written: &Diagram, drawing: Result<Drawing, Error>) -> Result<measure::Measures, Error> {
    let drawing = drawing?;
    Ok(measure::measures(&written.wrapped(drawing.wrap), &drawing))
}

/// Routes and draws `placement`, refused before it takes a step when its blocks are too wide or too large.
fn drawn(diagram: &Diagram, placement: &Placement, max_width: u16, budget: &mut Budget) -> Result<Drawing, Error> {
    laid_out(placement, max_width, budget)?;
    routed(diagram, placement, max_width, budget)
}

/// Routes and draws `placement`, its layout's steps already taken; again when a label is lost that has a room, and the
/// second drawing is kept when it loses fewer.
fn routed(diagram: &Diagram, placement: &Placement, max_width: u16, budget: &mut Budget) -> Result<Drawing, Error> {
    let on_its_line: BTreeSet<usize> = (0..diagram.edges.len()).filter(|&edge| placement.lines[edge].is_some()).collect();
    let first = parts(diagram, placement, &on_its_line, budget)?;
    let lost = first.lost_labels(diagram);
    let with_room = lost.iter().copied().filter(|&edge| placement.labels[edge].is_some());
    let held: BTreeSet<usize> = with_room.chain(on_its_line.iter().copied()).collect();
    if held == on_its_line {
        return draw::draw(diagram, first, max_width);
    }
    parts(diagram, placement, &held, budget)
        .ok()
        .filter(|second| second.lost_labels(diagram).len() < lost.len())
        .and_then(|second| draw::draw(diagram, second, max_width).ok())
        .map_or_else(|| draw::draw(diagram, first, max_width), Ok)
}

/// Where each part of `diagram` goes, its edges routed on `placement`, those in `held` through the room kept for their label.
fn parts(diagram: &Diagram, placement: &Placement, held: &BTreeSet<usize>, budget: &mut Budget) -> Result<draw::Parts, Error> {
    let routed = route::route(diagram, placement, held, budget)?;
    let labels = edge_label::place(diagram, &routed.routes, &routed.grid, placement);
    let end_labels = edge_label::place_ends(diagram, &routed.routes, &routed.grid, &labels);
    Ok(draw::Parts {
        nodes: placement.nodes.clone(),
        groups: placement.groups.clone(),
        titles: routed.titles,
        dividers: placement.dividers.clone(),
        routes: routed.routes,
        labels,
        end_labels,
    })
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

/// Whether `cell` is one of `rect`'s.
fn holds(rect: Rect, cell: Point) -> bool {
    (rect.x..rect.x + rect.width).contains(&cell.x) && (rect.y..rect.y + rect.height).contains(&cell.y)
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

        let drawn = drawn(&diagram, &placement, 20, &mut budget);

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
                "       ▼         │        ▼        ",
                "┌──────────────┐ │┌───────────────┐",
                "│ First option │ ││ Second option │",
                "└──────────────┘ │└───────────────┘",
                "                 │                 ",
                "                 │                 ",
                "                 ▼                 ",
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
                "  ▼      ▼  ",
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
                "  ▼         ",
                "┌───┐       ",
                "│ F │       ",
                "└───┘       ",
            ]
        );
    }

    #[test]
    fn a_head_at_either_end_has_its_line_straight_behind_it() {
        let source = "flowchart TD\n  W[Web app] -->|request| A[API]\n  A -->|response| W\n  A <-->|read and write| D[(Database)]\n  A -->|publish| Q[Queue]\n  Q -->|deliver| A";

        assert_eq!(
            rows(&render(source, 80).unwrap().canvas).iter().map(|row| row.trim_end()).collect::<Vec<_>>()[5..12],
            [
                "                         ▼ │",
                "                      ┌────┴──┐",
                "       ┌─────────────►┤  API  │",
                "       │              └──┬────┘",
                "read and write           │ ▲",
                "       │         publish │ │ deliver",
                "       ▼                 ▼ │",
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

        let folded = drawn(&diagram, &layout::place(&diagram, Fit::Folded { columns: 40 }), 80, &mut Budget::new(MAX_STEPS));
        let packed = render(source, 80);

        assert!(matches!(folded, Err(Error::TooWide { .. })), "{:?}", folded.map(|drawing| rows(&drawing.canvas)));
        assert!(packed.is_ok());
    }

    #[test]
    fn a_folded_drawing_whose_edges_cross_gives_way_to_a_packed_one_crossing_fewer() {
        let drawing = render(include_str!("../../tests/spike/collect-turn.mmd"), 80).unwrap();

        assert_eq!(Weight::of(&drawing), Weight { crossings: 0, rows: 57 });
    }

    #[test]
    fn a_folded_drawing_is_kept_when_the_packed_one_crosses_more() {
        let source =
            include_str!("../../corpus/flowchart/e2e--diagrams-flowchart-visual-check-7-should-render-a-flowchart-full-of-icons.mmd");

        assert_eq!(Weight::of(&render(source, 100).unwrap()), Weight { crossings: 6, rows: 93 });
    }

    #[test]
    fn a_flowchart_too_wide_wraps_its_labels_narrower_before_it_folds() {
        let source = include_str!("../../corpus/flowchart/e2e--platform-dev-diagrams-layout-tests-life-choices.mmd");
        let diagram = flowchart::read_source(source).unwrap();

        let wide = drawn(&diagram, &layout::place(&diagram, Fit::Tight), 100, &mut Budget::new(MAX_STEPS));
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
        assert_eq!(rows[1], "│ A ├───────►│ B │");
        assert_eq!(rows[3..6], ["  │               ", " go               ", "  ▼               "]);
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
                "     ▼ 0..* ",
                " ┌────────┐ ",
                " │ Ticket │ ",
                " └────────┘ ",
            ]
        );
    }
}
