//! Where edges sharing a way out of a block part, and where those sharing a way in meet.

use std::collections::HashMap;
use std::ops::Range;

use vt_canvas::{Point, Rect};

use super::search::Found;
use crate::graph::holds;
use crate::graph::port::Joins;

/// Cells of a straight leg at an end of a route its trunk's edges may leave or join it at.
const STUB: usize = 2;

/// A cell of a route the other edges of its trunk may leave or join it at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tap {
    pub(super) cell: Point,
    pub(super) route: usize,
    /// The cell's place along the route.
    pub(super) position: usize,
    /// Steps an edge joining here pays on top of its own: the cells along the route from here to its last legs.
    pub(super) toll: u32,
}

/// The cells edges sharing a way out of a block may leave each other at, and those edges sharing a way in may
/// join each other at, by trunk.
///
/// Along a route every edge leaving comes before any edge joining, so none reads as going from one to the other.
#[derive(Debug, Clone, Default)]
pub(super) struct Trunks {
    leaving: HashMap<u16, Vec<Tap>>,
    joining: HashMap<u16, Vec<Tap>>,
    /// By route, the last place an edge leaves it at and the first place an edge joins it at.
    last_left: HashMap<usize, usize>,
    first_joined: HashMap<usize, usize>,
}

impl Trunks {
    /// Where an edge of `trunk` may still leave the routes sharing its way out.
    pub(super) fn ways_off(&self, trunk: Option<u16>) -> Vec<Tap> {
        let taps = trunk.and_then(|trunk| self.leaving.get(&trunk)).map_or(&[][..], Vec::as_slice);
        taps.iter().filter(|tap| self.first_joined.get(&tap.route).is_none_or(|&joined| tap.position < joined)).copied().collect()
    }

    /// Where an edge of `trunk` may still join the routes sharing its way in.
    pub(super) fn ways_in(&self, trunk: Option<u16>) -> Vec<Tap> {
        let taps = trunk.and_then(|trunk| self.joining.get(&trunk)).map_or(&[][..], Vec::as_slice);
        taps.iter().filter(|tap| self.last_left.get(&tap.route).is_none_or(|&left| tap.position > left)).copied().collect()
    }

    /// Notes where `found` leaves and joins earlier routes, then offers cells it laid itself to the edges of its
    /// trunks: to leave it at, the leg between its first two turns and the [`STUB`] cells before; to join it at, any
    /// cell up to the leg between its last two turns and the cells after, a cell before that leg for its toll.
    /// So edges part right after their source, and meet where their ways meet, else right before their target.
    /// Edges leave it before the `room` its label goes on and join it after, so its label stands on a line of its own.
    pub(super) fn add(&mut self, index: usize, found: &Found, joins: Joins, room: Option<Rect>) {
        if let Some(tap) = found.left {
            let last = self.last_left.entry(tap.route).or_insert(tap.position);
            *last = tap.position.max(*last);
        }
        if let Some(tap) = found.joined {
            let first = self.first_joined.entry(tap.route).or_insert(tap.position);
            *first = tap.position.min(*first);
        }
        let cells = &found.route.cells;
        let own = found.own.start.max(1)..found.own.end.min(cells.len() - 1);
        let turns = |position: &usize| {
            cells.get(position + 1).is_some_and(|after| (cells[position - 1].x == cells[*position].x) != (cells[*position].x == after.x))
        };
        let turns: Vec<usize> = own.clone().filter(turns).collect();
        let (first, last) = (turns.first().copied().unwrap_or(own.end), turns.last().copied().unwrap_or(own.start));
        let first_legs = own.start.max(first.saturating_sub(STUB))..turns.get(1).map_or(first, |turn| turn + 1).min(own.end);
        let first_legs = if turns.is_empty() { own.start..own.end.min(own.start + STUB) } else { first_legs };
        let last_legs = turns.iter().rev().nth(1).copied().unwrap_or(last)..own.end.min(last + 1 + STUB);
        let last_legs = if turns.is_empty() { own.start.max(own.end.saturating_sub(STUB))..own.end } else { last_legs };
        let in_the_room = |cell: &Point| room.is_some_and(|room| holds(room, *cell));
        let label = cells.iter().position(in_the_room).zip(cells.iter().rposition(in_the_room));
        let (left_before, joined_from) = label.map_or((own.end, own.start), |(first, last)| (first, own.start.max(last + 1)));
        let first_legs = first_legs.start..first_legs.end.min(left_before);
        let taps = |legs: Range<usize>, toll_free: usize| {
            let toll = move |position: usize| u32::try_from(toll_free.saturating_sub(position)).unwrap_or(u32::MAX);
            legs.map(move |position| Tap { cell: cells[position], route: index, position, toll: toll(position) })
        };
        if let Some(trunk) = joins.exit.trunk {
            self.leaving.entry(trunk).or_default().extend(taps(first_legs.clone(), first_legs.start));
        }
        if let Some(trunk) = joins.entry.trunk {
            self.joining.entry(trunk).or_default().extend(taps(joined_from..last_legs.end, last_legs.start));
        }
    }
}
