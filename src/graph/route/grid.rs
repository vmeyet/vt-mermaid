//! What each cell of the grid holds for the search: nodes, frames, lines already laid and the room kept for labels.

use std::ops::Range;

use vt_canvas::{Direction, Point, Rect};

use super::{Route, Straight};
use crate::cell::cell;
use crate::graph::diagram::{Diagram, Figure, GroupKind};
use crate::graph::layout::{Divider, Placement};
use crate::graph::shape;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::graph) enum Use {
    Free,
    /// A node, a frame corner or title, an edge's turn, arrow or crossing.
    Blocked,
    /// One straight line runs through, horizontally or not; another may cross it at a right angle.
    Line {
        horizontal: bool,
    },
    /// A straight line several edges of one trunk share: crossed like a line, never the place of a label.
    Trunk {
        horizontal: bool,
    },
    /// A node's border cell: edges join it, never pass it.
    Border,
    /// A node of one cell: any number of edges join it, from any side.
    Hub,
    /// A frame's top side under its title: an edge passes behind the title when no other cell will do.
    Title,
    /// Free, and kept for the label of an edge: the edge runs through it, horizontally or not, and anything else
    /// there pays.
    Kept {
        edge: u16,
        horizontal: bool,
    },
}

/// What each cell holds, for the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::graph) struct Grid {
    pub(in crate::graph) width: usize,
    pub(in crate::graph) height: usize,
    pub(in crate::graph) cells: Vec<Use>,
}

impl Grid {
    pub(super) fn new(diagram: &Diagram, placement: &Placement, titles: &[Rect]) -> Self {
        let mut grid = Self::empty(placement.size.width, placement.size.height);
        for ((group, rect), title) in diagram.groups.iter().zip(&placement.groups).zip(titles) {
            if group.kind == GroupKind::Framed {
                grid.frame(*rect, *title);
            }
        }
        for divider in &placement.dividers {
            grid.divider(*divider);
        }
        for (node, rect) in diagram.nodes.iter().zip(&placement.nodes) {
            grid.node(*rect);
            if let Figure::Shape(shape) = node.figure {
                for row in shape::rules(*rect, shape, &node.label, &node.compartments) {
                    grid.set(Point::new(rect.x, row), Use::Blocked);
                    grid.set(Point::new(rect.x + rect.width.saturating_sub(1), row), Use::Blocked);
                }
            }
        }
        for (edge, (rect, end)) in
            placement.labels.iter().zip(&diagram.edges).enumerate().filter_map(|(edge, (rect, ends))| Some((edge, ((*rect)?, ends.from))))
        {
            let horizontal = placement.lines[edge].is_none() && matches!(diagram.flow_around(end), Direction::Left | Direction::Right);
            grid.fill(rect, Use::Kept { edge: cell(edge), horizontal });
        }
        for (edge, round) in diagram.edges.iter().zip(&placement.loops).filter_map(|(edge, round)| Some((edge, round.as_ref()?))) {
            grid.fill(round.inside(), Use::Blocked);
            grid.add(&round.route, &(0..round.route.cells.len()), Straight::of(edge));
            if let Some(label) = round.label {
                grid.fill(Rect { x: label.x - 1, width: label.width + 2, ..label }, Use::Blocked);
            }
        }
        grid
    }

    pub(super) fn empty(width: u16, height: u16) -> Self {
        let (width, height) = (usize::from(width), usize::from(height));
        Self { width, height, cells: vec![Use::Free; width * height] }
    }

    pub(in crate::graph) fn get(&self, at: Point) -> Use {
        self.index(at).map_or(Use::Blocked, |index| self.cells[index])
    }

    pub(in crate::graph) fn set(&mut self, at: Point, cell: Use) {
        if let Some(index) = self.index(at) {
            self.cells[index] = cell;
        }
    }

    /// Frees what is still kept of `room` for the label of `edge`.
    pub(in crate::graph) fn release(&mut self, edge: usize, room: Rect) {
        for cell in (room.y..room.y + room.height).flat_map(|y| (room.x..room.x + room.width).map(move |x| Point::new(x, y))) {
            if matches!(self.get(cell), Use::Kept { edge: kept, .. } if usize::from(kept) == edge) {
                self.set(cell, Use::Free);
            }
        }
    }

    fn index(&self, at: Point) -> Option<usize> {
        let (x, y) = (usize::from(at.x), usize::from(at.y));
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    pub(super) fn fill(&mut self, rect: Rect, cell: Use) {
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                self.set(Point::new(x, y), cell);
            }
        }
    }

    pub(super) fn node(&mut self, rect: Rect) {
        if rect.width == 1 && rect.height == 1 {
            self.set(Point::new(rect.x, rect.y), Use::Hub);
            return;
        }
        self.fill(rect, Use::Border);
        self.fill(Rect::new(rect.x + 1, rect.y + 1, rect.width.saturating_sub(2), rect.height.saturating_sub(2)), Use::Blocked);
    }

    /// A frame's sides may be crossed, its corners may not, its title at a price.
    fn frame(&mut self, rect: Rect, title: Rect) {
        let (right, bottom) = (rect.x + rect.width - 1, rect.y + rect.height - 1);
        for x in rect.x..=right {
            self.set(Point::new(x, rect.y), Use::Line { horizontal: true });
            self.set(Point::new(x, bottom), Use::Line { horizontal: true });
        }
        for y in rect.y..=bottom {
            self.set(Point::new(rect.x, y), Use::Line { horizontal: false });
            self.set(Point::new(right, y), Use::Line { horizontal: false });
        }
        for corner in [Point::new(rect.x, rect.y), Point::new(right, rect.y), Point::new(rect.x, bottom), Point::new(right, bottom)] {
            self.set(corner, Use::Blocked);
        }
        self.fill(title, Use::Title);
    }

    /// A divider may be crossed like a frame's side, never where it meets the frame.
    fn divider(&mut self, divider: Divider) {
        let horizontal = divider.from.y == divider.to.y;
        let cells = Rect::new(divider.from.x, divider.from.y, divider.to.x - divider.from.x + 1, divider.to.y - divider.from.y + 1);
        self.fill(cells, Use::Line { horizontal });
        self.set(divider.from, Use::Blocked);
        self.set(divider.to, Use::Blocked);
    }

    /// Lays the cells of `route` it does not share on the grid so later routes only cross it at a right angle, away
    /// from its turns and ends; the cells it shares with its trunk are no place for a label any more, and no route
    /// crosses where it leaves or joins the trunk.
    pub(super) fn add(&mut self, route: &Route, own: &Range<usize>, straight: Straight) {
        let last = route.cells.len() - 1;
        let tip = |index: usize| index <= usize::from(straight.from) || index + usize::from(straight.to) > last;
        for (index, &cell) in route.cells.iter().enumerate().skip(1) {
            let horizontal = route.cells[index - 1].y == cell.y;
            let turns = index < last && (route.cells[index + 1].y == cell.y) != horizontal;
            let shared = !own.contains(&index);
            let at_the_trunk = index + 1 == own.start || index == own.end;
            let next = match self.get(cell) {
                _ if tip(index) && index < last => Use::Blocked,
                Use::Free | Use::Kept { .. } if !turns && index < last => Use::Line { horizontal },
                Use::Line { horizontal } | Use::Trunk { horizontal } if shared && !at_the_trunk => Use::Trunk { horizontal },
                _ => Use::Blocked,
            };
            self.set(cell, next);
        }
        for &end in route.cells.first().into_iter().chain([&route.end]) {
            if self.get(end) != Use::Hub {
                self.set(end, Use::Blocked);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_route_on_the_grid_blocks_its_turns_and_ends_and_lines_the_rest() {
        let mut grid = Grid::empty(20, 12);
        grid.node(Rect::new(2, 0, 7, 3));
        grid.node(Rect::new(2, 8, 7, 3));
        let route = Route { cells: vec![Point::new(5, 2), Point::new(5, 3), Point::new(6, 3), Point::new(7, 3)], end: Point::new(8, 3) };

        grid.add(&route, &(0..4), Straight::default());

        let uses = [(5, 2), (5, 3), (6, 3), (7, 3), (8, 3)].map(|(x, y)| grid.get(Point::new(x, y)));
        assert_eq!(uses, [Use::Blocked, Use::Blocked, Use::Line { horizontal: true }, Use::Blocked, Use::Blocked]);
    }
}
