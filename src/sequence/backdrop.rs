//! The colours behind a sequence diagram's cells: the areas its `rect`s and boxes fill.

use vt_canvas::{Canvas, Point, Rect};

use crate::Paint;
use crate::paint::Rgb;
use crate::style::Style;

/// The fill behind each cell of a canvas, row after row.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Backdrop {
    width: usize,
    fills: Vec<Option<Rgb>>,
}

/// An area filled inside its border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Filled {
    pub(super) border: Rect,
    pub(super) fill: Rgb,
}

impl Backdrop {
    /// The backdrop of a canvas `width` columns by `height` rows holding `areas`, each over those before it, then `cards`,
    /// which stand on them with no fill of their own.
    pub(super) fn new(width: u16, height: u16, areas: &[Filled], cards: &[Rect]) -> Self {
        let empty = Self { width: usize::from(width), fills: vec![None; usize::from(width) * usize::from(height)] };
        let filled = areas.iter().fold(empty, |under, area| under.with(inside(area.border), Some(area.fill)));
        cards.iter().fold(filled, |under, &card| under.with(card, None))
    }

    fn with(mut self, area: Rect, fill: Option<Rgb>) -> Self {
        let left = usize::from(area.x).min(self.width);
        let columns = left..(left + usize::from(area.width)).min(self.width);
        let rows = self.fills.chunks_exact_mut(self.width.max(1)).skip(usize::from(area.y)).take(usize::from(area.height));
        rows.filter_map(|row| row.get_mut(columns.clone())).for_each(|cells| cells.fill(fill));
        self
    }

    /// The fill behind the cell at `at`.
    pub(super) fn at(&self, at: Point) -> Option<Rgb> {
        self.fills.get(usize::from(at.y) * self.width + usize::from(at.x)).copied().flatten()
    }

    /// Fills the cells of `canvas`, where nothing is drawn yet.
    pub(super) fn paint(&self, canvas: &mut Canvas<Paint>) {
        for (y, row) in (0..).zip(self.fills.chunks_exact(self.width.max(1))) {
            for (x, fill) in (0..).zip(row) {
                if let Some(paint) = (Style { fill: *fill, ..Style::default() }).inside() {
                    canvas.text(Point::new(x, y), " ", paint);
                }
            }
        }
    }
}

fn inside(border: Rect) -> Rect {
    Rect::new(border.x + 1, border.y + 1, border.width.saturating_sub(2), border.height.saturating_sub(2))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb::new(255, 0, 0);
    const BLUE: Rgb = Rgb::new(0, 0, 255);

    /// The fill of each cell, a letter per colour.
    fn rows(backdrop: &Backdrop, width: u16, height: u16) -> Vec<String> {
        let letter = |fill: Option<Rgb>| if fill == Some(RED) { 'r' } else { fill.map_or('.', |_| 'b') };
        (0..height).map(|y| (0..width).map(|x| letter(backdrop.at(Point::new(x, y)))).collect()).collect()
    }

    #[test]
    fn an_area_fills_inside_its_border_over_those_before_it_and_a_card_clears_it() {
        let areas = [Filled { border: Rect::new(0, 0, 8, 5), fill: RED }, Filled { border: Rect::new(3, 1, 4, 3), fill: BLUE }];

        let backdrop = Backdrop::new(8, 5, &areas, &[Rect::new(1, 1, 1, 2)]);

        assert_eq!(rows(&backdrop, 8, 5), ["........", "..rrrrr.", "..rrbbr.", ".rrrrrr.", "........"]);
    }

    #[test]
    fn an_area_past_the_canvas_is_cut_to_it() {
        let backdrop = Backdrop::new(3, 3, &[Filled { border: Rect::new(1, 1, 9, 9), fill: RED }], &[]);

        assert_eq!(rows(&backdrop, 3, 3), ["...", "...", "..r"]);
    }
}
