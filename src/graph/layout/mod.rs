//! The layout: each group laid out in layers as one block of its parent, so its nodes stay inside its frame.

mod acyclic;
mod coordinate;
mod grid;
mod inward;
mod layered;
mod loops;
mod order;
mod pairs;
mod rank;

use vt_canvas::{Direction, Point, Rect};

use self::coordinate::Apart;
use self::layered::{Fold, Gaps, Link, Position, Room, Span};
use self::loops::{Loop, Looped};
use self::pairs::{Edges, Joining};
use super::diagram::{Diagram, End, GroupKind, Head, Layout, Sides};
use super::shape::{self, Size};
use crate::label::Label;

/// Empty cells kept around the drawing so edges can go round it.
pub(crate) const MARGIN: u16 = 3;
/// Cells between a group's frame and what it holds, on every side.
pub(crate) const GROUP_PADDING: i32 = 2;
/// A frame title sits between `┌─ ` and ` ─┐`.
const TITLE_FRAME: i32 = 6;

/// Where every node and group lands, in grid cells, [`MARGIN`] included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Placement {
    pub(crate) nodes: Vec<Rect>,
    pub(crate) groups: Vec<Rect>,
    /// The room kept for each edge's label, when it has one.
    pub(crate) labels: Vec<Option<Rect>>,
    /// The column of each edge laid out on a line of its own: one of a pair, or beside the group it goes into.
    pub(crate) lines: Vec<Option<u16>>,
    /// Each edge from a block back to itself laid out beside it: none for the others, nor for one the router finds a way.
    pub(crate) loops: Vec<Option<Loop>>,
    /// The sides each edge leaves and joins through: those it names, turned a quarter where a grid was.
    pub(crate) sides: Vec<Option<Sides>>,
    /// Whether the edges of one side of a block share a trunk even when the side has room for each.
    pub(crate) shares_ways: bool,
    /// The dashed lines between concurrent regions, each from one side of the frame holding them to the other.
    pub(crate) dividers: Vec<Divider>,
    pub(crate) size: Size,
    /// The steps ordering the layers took, on top of those the cells covered count for.
    pub(crate) steps: usize,
}

/// A line between two concurrent regions, its ends on the frame holding them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Divider {
    pub(super) from: Point,
    pub(super) to: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Node(usize),
    Group(usize),
}

impl Item {
    fn end(self) -> End {
        match self {
            Self::Node(index) => End::Node(index),
            Self::Group(index) => End::Group(index),
        }
    }
}

/// A container's content, its children at cells relative to its top-left corner.
#[derive(Debug, Clone, Default)]
struct Arrangement {
    width: i32,
    height: i32,
    children: Vec<Child>,
    labels: Vec<Kept>,
    /// The edges, laid in it or in a group it holds, whose sides a grid turned a quarter.
    turned: Vec<usize>,
    /// The steps ordering its layers and those of the groups it holds took.
    steps: usize,
}

/// A container's blocks laid out: each one's top-left corner, the room kept for labels, the edges laid there
/// whose sides a grid turned a quarter, and the steps ordering its layers took.
#[derive(Debug, Clone, Default)]
struct Laid {
    corners: Vec<Offset>,
    labels: Vec<Kept>,
    turned: Vec<usize>,
    steps: usize,
}

/// Columns and rows, signed for the sums.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Extent {
    pub(crate) width: i32,
    pub(crate) height: i32,
}

/// Cells right of and below a top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Offset {
    x: i32,
    y: i32,
}

/// The room kept for an edge's label, relative to its container's top-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Kept {
    edge: usize,
    x: i32,
    y: i32,
    width: i32,
    /// The column of its line, for an edge of a pair; the rest of the room is its label's.
    line: Option<i32>,
}

impl Kept {
    fn rect(self) -> Rect {
        Rect::new(to_cells(self.x), to_cells(self.y), to_cells(self.width), 1)
    }
}

#[derive(Debug, Clone)]
struct Child {
    item: Item,
    x: i32,
    y: i32,
    size: Looped,
    /// Cells from its sides to its content.
    padding: i32,
    /// A group's own content; empty for a node.
    content: Arrangement,
}

/// How much room a layout takes across the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fit {
    /// Blocks and links well apart.
    Loose,
    /// As close as still reads.
    Tight,
    /// Tight, and ranks going down wider than `columns` folded into as many as it takes.
    Folded { columns: i32 },
    /// Folded, and no room kept for the links passing a rank nor for labels: the last resort, as edges then cross.
    Packed { columns: i32 },
}

impl Fit {
    /// The fit inside a group's `padding`.
    fn inside(self, padding: i32) -> Self {
        match self {
            Self::Folded { columns } => Self::Folded { columns: columns - 2 * padding },
            Self::Packed { columns } => Self::Packed { columns: columns - 2 * padding },
            fit => fit,
        }
    }
}

/// Lays `diagram` out in cells.
pub(super) fn place(diagram: &Diagram, fit: Fit) -> Placement {
    let root = arrange(diagram, None, fit);
    let margin = i32::from(MARGIN);
    let mut placement = Placement {
        nodes: vec![Rect::new(0, 0, 0, 0); diagram.nodes.len()],
        groups: vec![Rect::new(0, 0, 0, 0); diagram.groups.len()],
        labels: vec![None; diagram.edges.len()],
        lines: vec![None; diagram.edges.len()],
        loops: Vec::new(),
        sides: diagram.edges.iter().map(|edge| edge.sides).collect(),
        shares_ways: matches!(fit, Fit::Folded { .. } | Fit::Packed { .. }),
        dividers: Vec::new(),
        size: Size { width: to_cells(root.width + 2 * margin), height: to_cells(root.height + 2 * margin) },
        steps: root.steps,
    };
    for (item, rect) in flatten(&root, margin, margin) {
        match item {
            Item::Node(index) => placement.nodes[index] = rect,
            Item::Group(index) => placement.groups[index] = rect,
        }
    }
    for kept in kept(&root, margin, margin) {
        placement.labels[kept.edge] = diagram.edges[kept.edge].label.is_some().then(|| kept.rect());
        placement.lines[kept.edge] = kept.line.map(to_cells);
    }
    for &edge in &root.turned {
        placement.sides[edge] = placement.sides[edge].map(grid::turned);
    }
    let rect = |end: End| match end {
        End::Node(index) => placement.nodes[index],
        End::Group(index) => placement.groups[index],
    };
    let (loops, inward) = (loops::laid(diagram, rect), inward::kept(diagram, rect));
    for kept in inward {
        placement.labels[kept.edge] = Some(kept.label);
        placement.lines[kept.edge] = Some(kept.line);
    }
    Placement { dividers: dividers(diagram, &placement.groups), loops, ..placement }
}

/// A line between each two concurrent regions of a frame, in the middle of the ranks' gap between them, from one side
/// of the frame to the other.
fn dividers(diagram: &Diagram, groups: &[Rect]) -> Vec<Divider> {
    let mut dividers = Vec::new();
    for (frame_index, frame) in groups.iter().enumerate() {
        let vertical = matches!(diagram.groups[frame_index].flow, Direction::Down | Direction::Up);
        let mut regions: Vec<Rect> = (0..diagram.groups.len())
            .filter(|&index| diagram.groups[index].parent == Some(frame_index) && diagram.groups[index].kind == GroupKind::Region)
            .map(|index| groups[index])
            .collect();
        regions.sort_by_key(|rect| if vertical { rect.y } else { rect.x });
        let (right, bottom) = (frame.x + frame.width.saturating_sub(1), frame.y + frame.height.saturating_sub(1));
        for pair in regions.windows(2) {
            let (first, second) = (pair[0], pair[1]);
            dividers.push(if vertical {
                let y = (first.y + first.height + second.y) / 2;
                Divider { from: Point::new(frame.x, y), to: Point::new(right, y) }
            } else {
                let x = (first.x + first.width + second.x) / 2;
                Divider { from: Point::new(x, frame.y), to: Point::new(x, bottom) }
            });
        }
    }
    dividers
}

/// The children of `container` placed as the diagram's layout says, each child group arranged first.
fn arrange(diagram: &Diagram, container: Option<usize>, fit: Fit) -> Arrangement {
    let items = items(diagram, container);
    let contents: Vec<Arrangement> = items
        .iter()
        .map(|item| match item {
            Item::Node(_) => Arrangement::default(),
            Item::Group(index) => arrange(diagram, Some(*index), fit.inside(padding(diagram, *item))),
        })
        .collect();
    let flow = container.map_or(diagram.flow, |group| diagram.groups[group].flow);
    let vertical = matches!(flow, Direction::Down | Direction::Up);
    let sizes: Vec<Looped> = items.iter().zip(&contents).map(|(item, content)| size(diagram, *item, content)).collect();
    let blocks = Blocks { items: &items, contents: &contents, sizes: &sizes, vertical };
    let Laid { corners, labels, turned, steps } = match diagram.layout {
        Layout::Layered | Layout::Placed => in_layers(diagram, &blocks, &joinings(diagram, container, &blocks, fit), flow, fit),
        Layout::Grid => on_grid(diagram, container, &blocks, fit),
    };
    let turned = turned.into_iter().chain(contents.iter().flat_map(|content| content.turned.iter().copied())).collect();
    let steps = steps + contents.iter().map(|content| content.steps).sum::<usize>();
    let children: Vec<Child> = items
        .into_iter()
        .zip(contents)
        .zip(sizes.iter().zip(corners))
        .map(|((item, content), (size, corner))| Child {
            item,
            x: corner.x,
            y: corner.y,
            size: *size,
            padding: padding(diagram, item),
            content,
        })
        .collect();
    let ends = children.iter().map(|child| (child.x + child.size.with_loops.width, child.y + child.size.with_loops.height));
    let label_ends = labels.iter().map(|label| (label.x + label.width, label.y + 1));
    let (width, height) = ends.chain(label_ends).fold((0, 0), |(width, height), (right, bottom)| (width.max(right), height.max(bottom)));
    Arrangement { width, height, children, labels, turned, steps }
}

/// Each block's top-left corner and the room kept for labels, in layers going the way `flow` says.
fn in_layers(diagram: &Diagram, blocks: &Blocks<'_>, links: &[Joining], flow: Direction, fit: Fit) -> Laid {
    let vertical = blocks.vertical;
    let spans: Vec<Span> = blocks.sizes.iter().map(|size| span(size.with_loops.width, size.with_loops.height, vertical)).collect();
    let joined: Vec<Link> = links.iter().map(|joining| joining.link).collect();
    let fold = match fit {
        Fit::Folded { columns } if vertical => Some(Fold { columns, links_take_room: true }),
        Fit::Packed { columns } if vertical => Some(Fold { columns, links_take_room: false }),
        _ => None,
    };
    let placed = layered::placed(&spans, &joined, gaps(vertical, fit, tips(diagram)), fold);
    let length = placed.blocks.iter().zip(&spans).map(|(position, span)| position.along + span.length).max().unwrap_or(0);
    let corner = |position: Position, span: Span| {
        let along = if matches!(flow, Direction::Up | Direction::Left) { length - position.along - span.length } else { position.along };
        if vertical { Offset { x: position.across, y: along } } else { Offset { x: along, y: position.across } }
    };
    let labels: Vec<Kept> = links
        .iter()
        .zip(&placed.labels)
        .filter_map(|(joining, position)| Some((joining, corner((*position)?, joining.link.label?.span))))
        .flat_map(|(joining, corner)| pairs::kept(diagram, joining.edges, corner, joining.link))
        .collect();
    let corners = placed.blocks.iter().zip(&spans).map(|(&position, &span)| corner(position, span)).collect();
    Laid { corners, labels, turned: Vec::new(), steps: placed.steps }
}

/// Each block's top-left corner and the room kept for labels, on a grid placing each edge's other end past the
/// side it names, then each invisible link's; a link naming none places nothing. Folded, the grid of the whole
/// diagram takes fewer columns once wider than allowed, turned a quarter or its blocks stacked; packed, the grid of
/// every group too.
fn on_grid(diagram: &Diagram, container: Option<usize>, blocks: &Blocks<'_>, fit: Fit) -> Laid {
    let link = |from: End, to: End, sides: Option<Sides>, label: Option<grid::Labelled>| {
        let ((from, from_middle), (to, to_middle)) = (blocks.middle(diagram, container, from)?, blocks.middle(diagram, container, to)?);
        Some(grid::Link { from, to, middles: [from_middle, to_middle], sides: sides?, label }).filter(|link| link.from != link.to)
    };
    let edges: Vec<(usize, grid::Link)> = diagram
        .edges
        .iter()
        .enumerate()
        .filter_map(|(index, edge)| {
            let label = edge.label.as_ref().map(|label| grid::Labelled { edge: index, width: i32::from(label.width) });
            Some((index, link(edge.from, edge.to, edge.sides, label)?))
        })
        .collect();
    let invisible = diagram.invisible.iter().filter_map(|invisible| link(invisible.from, invisible.to, invisible.sides, None));
    let joined: Vec<grid::Link> = edges.iter().map(|&(_, link)| link).chain(invisible).collect();
    let gaps = if fit == Fit::Loose { LOOSE_GRID } else { TIGHT_GRID };
    let columns = match fit {
        Fit::Packed { columns } => Some(columns),
        Fit::Folded { columns } if container.is_none() => Some(columns),
        _ => None,
    };
    let sizes: Vec<Extent> = blocks.sizes.iter().map(|size| size.with_loops).collect();
    let placed = match columns {
        Some(columns) => grid::fitted(&sizes, &joined, gaps, columns),
        None => grid::placed(&sizes, &joined, gaps, grid::Sideways::Beside),
    };
    let turned = if placed.turned { edges.iter().map(|&(index, _)| index).collect() } else { Vec::new() };
    Laid { corners: placed.corners, labels: placed.labels, turned, steps: 0 }
}

/// Cells between a grid's columns and between its rows: room for an edge to turn and its arrow.
const LOOSE_GRID: grid::Gaps = grid::Gaps { columns: 8, rows: 3 };
const TIGHT_GRID: grid::Gaps = grid::Gaps { columns: 4, rows: 3 };

/// The nodes and groups `container` holds directly, in the order the source first names them or a node of theirs.
fn items(diagram: &Diagram, container: Option<usize>) -> Vec<Item> {
    let nodes = (0..diagram.nodes.len()).filter(|&index| diagram.nodes[index].group == container).map(Item::Node);
    let groups = (0..diagram.groups.len()).filter(|&index| diagram.groups[index].parent == container).map(Item::Group);
    let mut items: Vec<Item> = nodes.chain(groups).collect();
    let first_named = |item: Item| match item {
        Item::Node(index) => diagram.nodes[index].order,
        Item::Group(group) => {
            let held = (0..diagram.nodes.len()).filter(|&node| diagram.holds(group, End::Node(node)));
            held.map(|node| diagram.nodes[node].order).min().unwrap_or(usize::MAX)
        }
    };
    items.sort_by_key(|&item| first_named(item));
    items
}

fn size(diagram: &Diagram, item: Item, content: &Arrangement) -> Looped {
    let own = match item {
        Item::Node(index) => {
            let node = &diagram.nodes[index];
            let size = shape::size(node.figure, &node.label, &node.compartments, diagram.flow_around(End::Node(index)));
            Extent { width: i32::from(size.width), height: i32::from(size.height) }
        }
        Item::Group(index) => {
            let padding = padding(diagram, item);
            let framed = diagram.groups[index].kind == GroupKind::Framed;
            let width =
                if framed { framed_width(content.width, padding, &diagram.groups[index].title) } else { content.width + 2 * padding };
            Extent { width, height: content.height + 2 * padding }
        }
    };
    let looped = loops::sized(diagram, item.end(), pairs::widened(diagram, item.end(), own));
    inward::sized(diagram, item.end(), looped)
}

/// Cells between a block's sides and what it holds: a frame keeps one more than an edge's tips take at one end, so
/// the edge turns before it crosses the frame.
fn padding(diagram: &Diagram, item: Item) -> i32 {
    match item {
        Item::Node(_) => 0,
        Item::Group(index) if diagram.groups[index].kind == GroupKind::Framed => frame_padding(diagram, GROUP_PADDING),
        Item::Group(_) => 0,
    }
}

/// Cells a frame keeps around what it holds: at least `least`, and one more than an edge's tips take at one end.
pub(crate) fn frame_padding(diagram: &Diagram, least: i32) -> i32 {
    least.max(tips(diagram).one_end + 1)
}

/// Columns a frame takes around content `width` wide, `padding` inside it each side, and wide enough for its title.
pub(crate) fn framed_width(width: i32, padding: i32, title: &Label) -> i32 {
    (width + 2 * padding).max(i32::from(title.width) + TITLE_FRAME)
}

fn span(width: i32, height: i32, vertical: bool) -> Span {
    if vertical { Span { length: height, breadth: width } } else { Span { length: width, breadth: height } }
}

/// Room for a bend and an arrow between ranks, and a cell for a bend each side of a label; going down a loose fit
/// keeps blocks four columns apart and links two, a tight one two and one.
/// Ranks keep room for the tips of an edge at both ends and a cell between them; tips of two cells or more at one end
/// (crow's feet) keep a line cell beside them too, before a label or another end's tips, so the line still shows
/// whether it is dashed.
fn gaps(vertical: bool, fit: Fit, tips: Tips) -> Gaps {
    let gaps = match (vertical, fit) {
        (true, Fit::Loose) => Gaps { rank: 3, around_label: 1, apart: Apart { blocks: 4, links: 2 } },
        (true, _) => Gaps { rank: 3, around_label: 1, apart: Apart { blocks: 2, links: 1 } },
        (false, _) => Gaps { rank: 6, around_label: 2, apart: Apart { blocks: 1, links: 1 } },
    };
    let (rank, around_label) = if tips.one_end >= 2 { (tips.both + 3, tips.one_end + 1) } else { (tips.both + 1, 0) };
    Gaps { rank: gaps.rank.max(rank), around_label: gaps.around_label.max(around_label), ..gaps }
}

/// The most cells an edge's tips take at its two ends together, and at one end, an arrow left out: every gap holds one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tips {
    pub(crate) both: i32,
    pub(crate) one_end: i32,
}

pub(crate) fn tips(diagram: &Diagram) -> Tips {
    let cells = |head: Head| if head == Head::Arrow { 0 } else { i32::from(head.straight()) };
    let ends = diagram.edges.iter().map(|edge| (cells(edge.start), cells(edge.end)));
    ends.fold(Tips { both: 0, one_end: 0 }, |most, (start, end)| Tips {
        both: most.both.max(start + end),
        one_end: most.one_end.max(start.max(end)),
    })
}

/// The room a label takes between two ranks: a row going down; going sideways its columns and one more, so a
/// line cell shows each side of it.
fn label_span(width: u16, vertical: bool) -> Span {
    if vertical { Span { length: 1, breadth: i32::from(width) } } else { Span { length: i32::from(width) + 1, breadth: 1 } }
}

/// The children of a container before they are placed.
#[derive(Debug, Clone, Copy)]
struct Blocks<'a> {
    items: &'a [Item],
    contents: &'a [Arrangement],
    sizes: &'a [Looped],
    vertical: bool,
}

impl Blocks<'_> {
    /// The block that is `end` or holds it, and the cells across the flow from the block's first cell to the
    /// middle of `end`: a link to a node inside a group is straight when it is in line with the node.
    fn joined(&self, diagram: &Diagram, container: Option<usize>, end: End) -> Option<(usize, i32)> {
        let (block, middle) = self.middle(diagram, container, end)?;
        Some((block, if self.vertical { middle.x } else { middle.y }))
    }

    /// The block that is `end` or holds it, and the cells from the block's top-left corner to the middle of `end`.
    fn middle(&self, diagram: &Diagram, container: Option<usize>, end: End) -> Option<(usize, Offset)> {
        let held = item_holding(diagram, container, end)?;
        let block = self.items.iter().position(|item| *item == held)?;
        let item = match end {
            End::Node(index) => Item::Node(index),
            End::Group(index) => Item::Group(index),
        };
        let (x, y, width, height) = if item == held {
            (0, 0, self.sizes[block].own.width, self.sizes[block].own.height)
        } else {
            let padding = padding(diagram, held);
            corner(&self.contents[block], item, padding, padding)?
        };
        Some((block, Offset { x: x + (width - 1) / 2, y: y + (height - 1) / 2 }))
    }
}

/// Where `item` lies inside `arrangement`, itself at (`x`, `y`), and its size.
fn corner(arrangement: &Arrangement, item: Item, x: i32, y: i32) -> Option<(i32, i32, i32, i32)> {
    arrangement.children.iter().find_map(|child| {
        let (left, top) = (x + child.x, y + child.y);
        if child.item == item {
            Some((left, top, child.size.own.width, child.size.own.height))
        } else {
            corner(&child.content, item, left + child.padding, top + child.padding)
        }
    })
}

/// The edges and invisible links joining two of the blocks, whatever their ends' depth inside them, two edges between
/// the same ends as one unless the fit packs.
fn joinings(diagram: &Diagram, container: Option<usize>, blocks: &Blocks<'_>, fit: Fit) -> Vec<Joining> {
    let edges = diagram.edges.iter().enumerate().map(|(index, edge)| (edge.from, edge.to, edge.label.as_ref(), Edges::One(index)));
    let invisible = diagram.invisible.iter().map(|link| (link.from, link.to, None, Edges::None));
    let links: Vec<Joining> = edges
        .chain(invisible)
        .filter_map(|(from, to, label, edges)| {
            let ((from, from_port), (to, to_port)) = (blocks.joined(diagram, container, from)?, blocks.joined(diagram, container, to)?);
            let label = label.map(|text| Room::centred(label_span(text.width, blocks.vertical)));
            Some(Joining { link: Link { from, to, label, breadth: 1, from_port, to_port }, edges })
        })
        .filter(|joining| joining.link.from != joining.link.to)
        .collect();
    if !blocks.vertical || matches!(fit, Fit::Packed { .. }) {
        return links;
    }
    pairs::paired(diagram, blocks.items.len(), &links).into_iter().map(|joining| pairs::beside_its_count(diagram, joining)).collect()
}

/// The child of `container` that is `end` or holds it.
fn item_holding(diagram: &Diagram, container: Option<usize>, end: End) -> Option<Item> {
    let parent = |item: Item| match item {
        Item::Node(node) => diagram.nodes[node].group,
        Item::Group(group) => diagram.groups[group].parent,
    };
    let start = match end {
        End::Node(node) => Item::Node(node),
        End::Group(group) => Item::Group(group),
    };
    std::iter::successors(Some(start), |&item| parent(item).map(Item::Group))
        .take(diagram.groups.len() + 1)
        .find(|&item| parent(item) == container)
}

fn flatten(arrangement: &Arrangement, x: i32, y: i32) -> Vec<(Item, Rect)> {
    arrangement
        .children
        .iter()
        .flat_map(|child| {
            let (left, top) = (x + child.x, y + child.y);
            let own =
                (child.item, Rect::new(to_cells(left), to_cells(top), to_cells(child.size.own.width), to_cells(child.size.own.height)));
            let inner = flatten(&child.content, left + child.padding, top + child.padding);
            std::iter::once(own).chain(inner)
        })
        .collect()
}

/// The room kept for each edge's label, in grid cells.
fn kept(arrangement: &Arrangement, x: i32, y: i32) -> Vec<Kept> {
    let own = arrangement.labels.iter().map(|kept| Kept { x: x + kept.x, y: y + kept.y, line: kept.line.map(|line| x + line), ..*kept });
    let inner =
        arrangement.children.iter().flat_map(|child| kept(&child.content, x + child.x + child.padding, y + child.y + child.padding));
    own.chain(inner).collect()
}

pub(crate) fn to_cells(value: i32) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

#[cfg(test)]
mod tests {
    use vt_canvas::Tip;

    use super::*;
    use crate::flowchart;
    use crate::graph::diagram::{Head, Sides};

    fn placed(source: &str, fit: Fit) -> (Diagram, Placement) {
        let diagram = flowchart::read_source(source).unwrap();
        let placement = place(&diagram, fit);
        (diagram, placement)
    }

    fn node(diagram: &Diagram, placement: &Placement, id: &str) -> Rect {
        placement.nodes[diagram.nodes.iter().position(|node| node.id == id).unwrap()]
    }

    #[test]
    fn a_chain_going_down_is_one_column_three_rows_apart() {
        let (diagram, placement) = placed("flowchart TB\n  A[Start] --> B[A longer step] --> C[End]", Fit::Loose);

        let rects = ["A", "B", "C"].map(|id| node(&diagram, &placement, id));
        assert_eq!(rects, [Rect::new(7, 3, 9, 3), Rect::new(3, 9, 17, 3), Rect::new(8, 15, 7, 3)]);
    }

    #[test]
    fn a_flow_going_up_or_left_puts_the_first_rank_last() {
        let (up, placement_up) = placed("flowchart BT\n  A --> B", Fit::Loose);
        let (left, placement_left) = placed("flowchart RL\n  A --> B", Fit::Loose);

        assert!(node(&up, &placement_up, "A").y > node(&up, &placement_up, "B").y);
        assert!(node(&left, &placement_left, "A").x > node(&left, &placement_left, "B").x);
    }

    #[test]
    fn a_group_is_one_block_whose_frame_holds_its_nodes_and_flows_its_own_way() {
        let source = "flowchart TB\n  A --> B\n  subgraph Side [Sideways]\n    direction LR\n    B --> C\n  end\n  C --> D";

        let (diagram, placement) = placed(source, Fit::Loose);

        let (frame, b, c) = (placement.groups[0], node(&diagram, &placement, "B"), node(&diagram, &placement, "C"));
        assert_eq!((b.y, c.x > b.x + b.width), (c.y, true));
        assert_eq!((frame.x, frame.y), (b.x - 2, b.y - 2));
        assert_eq!(frame.x + frame.width, c.x + c.width + 2);
        assert!(node(&diagram, &placement, "D").y >= frame.y + frame.height + 3);
    }

    #[test]
    fn a_link_to_a_node_inside_a_group_is_in_line_with_the_node() {
        let source = "flowchart TB\n  A --> C\n  subgraph Wide\n    direction LR\n    B[A first wide node] --> C\n  end";

        let (diagram, placement) = placed(source, Fit::Loose);

        let middle = |rect: Rect| rect.x + (rect.width - 1) / 2;
        assert_eq!(middle(node(&diagram, &placement, "A")), middle(node(&diagram, &placement, "C")));
    }

    #[test]
    fn room_is_kept_for_a_label_above_the_block_its_edge_leads_to() {
        let (diagram, placement) = placed("flowchart TB\n  A -->|yes| B\n  A -->|no| C", Fit::Loose);

        let b = node(&diagram, &placement, "B");
        assert_eq!(placement.labels[0], Some(Rect::new(b.x + 1, b.y - 2, 3, 1)));
        assert_eq!(placement.labels.len(), 2);
    }

    #[test]
    fn a_label_wider_than_the_blocks_widens_the_drawing() {
        let (_, placement) = placed("flowchart TB\n  A -->|a label far wider than its nodes| B", Fit::Loose);

        let label = placement.labels[0].unwrap();
        assert_eq!(label.width, 32);
        assert!(label.x + label.width + MARGIN <= placement.size.width, "{placement:?}");
    }

    fn placed_on_grid(source: &str, sides: &[[Direction; 2]], fit: Fit) -> (Diagram, Placement) {
        let mut diagram = flowchart::read_source(source).unwrap();
        diagram.layout = Layout::Grid;
        for (edge, &[from, to]) in diagram.edges.iter_mut().zip(sides) {
            edge.sides = Some(Sides { from, to });
        }
        let placement = place(&diagram, fit);
        (diagram, placement)
    }

    #[test]
    fn a_grid_puts_each_edge_s_target_past_the_side_it_names() {
        let sides = [[Direction::Right, Direction::Left], [Direction::Down, Direction::Up]];

        let (diagram, placement) = placed_on_grid("flowchart LR\n  A --> B\n  A --> C", &sides, Fit::Loose);

        let [a, b, c] = ["A", "B", "C"].map(|id| node(&diagram, &placement, id));
        assert_eq!((b.y, b.x), (a.y, a.x + a.width + 8));
        assert_eq!((c.x, c.y), (a.x, a.y + a.height + 3));
    }

    #[test]
    fn a_group_on_a_grid_is_one_block_of_its_parent_s_grid() {
        let sides = [[Direction::Right, Direction::Left], [Direction::Down, Direction::Up]];

        let (diagram, placement) = placed_on_grid("flowchart LR\n  subgraph G\n    B --> C\n  end\n  A --> B", &sides, Fit::Loose);

        let [a, b, c] = ["A", "B", "C"].map(|id| node(&diagram, &placement, id));
        assert!(placement.groups[0].y > a.y + a.height, "{placement:?}");
        assert_eq!((b.y, c.x > b.x + b.width), (c.y, true));
    }

    #[test]
    fn a_packed_grid_wider_than_allowed_turns_a_quarter_and_its_edges_sides_with_it() {
        let sides = [[Direction::Right, Direction::Left]; 2];

        let (diagram, placement) = placed_on_grid("flowchart LR\n  A --> B\n  B --> C", &sides, Fit::Packed { columns: 10 });

        let [a, b, c] = ["A", "B", "C"].map(|id| node(&diagram, &placement, id));
        assert_eq!((a.x, b.x), (b.x, c.x));
        assert!(a.y < b.y && b.y < c.y, "{placement:?}");
        assert_eq!(placement.sides, [Some(Sides { from: Direction::Down, to: Direction::Up }); 2]);
    }

    #[test]
    fn a_packed_grid_within_the_columns_allowed_keeps_its_edges_sides() {
        let sides = [[Direction::Right, Direction::Left]; 2];

        let (_, placement) = placed_on_grid("flowchart LR\n  A --> B\n  B --> C", &sides, Fit::Packed { columns: 80 });

        assert_eq!(placement.sides, [Some(Sides { from: Direction::Right, to: Direction::Left }); 2]);
    }

    #[test]
    fn an_invisible_link_ranks_its_nodes_without_an_edge() {
        let (diagram, placement) = placed("flowchart LR\n  A ~~~ B", Fit::Loose);

        assert!(node(&diagram, &placement, "B").x >= node(&diagram, &placement, "A").x + 5 + 6);
    }

    #[test]
    fn a_tight_fit_stands_blocks_closer_and_a_folded_one_asks_edges_to_share() {
        let source = "flowchart TB\n  A --> B & C";

        let gap = |fit: Fit| {
            let (diagram, placement) = placed(source, fit);
            let (b, c) = (node(&diagram, &placement, "B"), node(&diagram, &placement, "C"));
            (c.x - b.x - b.width, placement.shares_ways)
        };

        assert_eq!([Fit::Loose, Fit::Tight, Fit::Folded { columns: 80 }].map(gap), [(4, false), (2, false), (2, true)]);
    }

    #[test]
    fn a_rank_wider_than_the_columns_is_folded_inside_a_group_too() {
        let source = "flowchart TB\n  subgraph G\n    A --> B[First option] & C[Second option] & D[Third option]\n  end";

        let (diagram, placement) = placed(source, Fit::Folded { columns: 44 });
        let (_, packed) = placed(source, Fit::Packed { columns: 44 });

        let rows: Vec<u16> = ["B", "C", "D"].map(|id| node(&diagram, &placement, id).y).to_vec();
        assert!(rows[0] == rows[1] && rows[2] > rows[1], "{rows:?}");
        assert!(placement.groups[0].width <= 44 && packed.groups[0].width <= placement.groups[0].width);
    }

    #[test]
    fn a_frame_keeps_room_for_the_tips_of_the_edges_leaving_what_it_holds() {
        let source = "flowchart TB\n  subgraph G\n    A\n  end\n  A --> B";
        let (mut diagram, plain) = placed(source, Fit::Loose);
        diagram.edges[0].start = Head::Tips(&[Tip::Bar, Tip::Ring]);

        let tipped = place(&diagram, Fit::Loose);

        let room = |placement: &Placement| placement.nodes[0].x - placement.groups[0].x;
        assert_eq!((room(&plain), room(&tipped)), (2, 3));
    }

    #[test]
    fn ranks_joined_by_crow_s_feet_keep_a_line_cell_beside_each_end_s() {
        let (mut diagram, plain) = placed("flowchart TB\n  A --> B", Fit::Loose);
        diagram.edges[0].start = Head::Tips(&[Tip::Bar, Tip::Bar]);
        diagram.edges[0].end = Head::Tips(&[Tip::Fork, Tip::Ring]);

        let tipped = place(&diagram, Fit::Loose);

        let gap = |placement: &Placement| placement.nodes[1].y - (placement.nodes[0].y + placement.nodes[0].height);
        assert_eq!((gap(&plain), gap(&tipped)), (3, 7));
    }

    #[test]
    fn a_label_between_crow_s_feet_keeps_a_line_cell_from_each_end_s() {
        let (mut diagram, plain) = placed("flowchart TB\n  A -->|has| B", Fit::Loose);
        diagram.edges[0].start = Head::Tips(&[Tip::Bar, Tip::Bar]);
        diagram.edges[0].end = Head::Tips(&[Tip::Fork, Tip::Ring]);

        let tipped = place(&diagram, Fit::Loose);

        let above = |placement: &Placement| placement.labels[0].unwrap().y - (placement.nodes[0].y + placement.nodes[0].height);
        let below = |placement: &Placement| placement.nodes[1].y - placement.labels[0].unwrap().y - 1;
        assert_eq!((above(&plain), below(&plain)), (1, 1));
        assert_eq!((above(&tipped), below(&tipped)), (3, 3));
    }
}
