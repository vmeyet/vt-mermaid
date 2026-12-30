//! A bar along a row, its length a share of a scale, to an eighth of a column.

use vt_canvas::{Canvas, Point};

use crate::{Paint, Role};

/// Eighths in a column, which vt-canvas fills a row by.
const EIGHTHS: u32 = 8;

/// A bar going right from the left of a cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Bar {
    pub(crate) at: Point,
    /// Its length in eighths of a column.
    pub(crate) eighths: u32,
}

impl Bar {
    /// A bar from `at` over a `share`, from 0 to 1, of a scale `columns` wide: an eighth at least for any share above 0, so
    /// a small one never looks like none.
    pub(crate) fn new(at: Point, share: f64, columns: u16) -> Self {
        let scale = u32::from(columns) * EIGHTHS;
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped within 0 to the scale")]
        let eighths = (share.clamp(0.0, 1.0) * f64::from(scale)).round() as u32;
        Self { at, eighths: if share > 0.0 { eighths.max(1) } else { 0 } }
    }

    /// Fills it, `top` rows down.
    pub(crate) fn draw(self, canvas: &mut Canvas<Paint>, top: u16, role: Role) {
        let start = u32::from(self.at.x) * EIGHTHS;
        canvas.fill_row(self.at.y + top, start..start + self.eighths, role.into());
    }
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;

    fn eighths(share: f64) -> u32 {
        Bar::new(Point::new(0, 0), share, 10).eighths
    }

    #[test]
    fn a_bar_is_its_share_of_the_scale_to_the_nearest_eighth() {
        assert_eq!([1.0, 0.5, 0.33].map(eighths), [80, 40, 26]);
    }

    #[test]
    fn a_share_above_zero_shows_an_eighth_at_least_and_zero_nothing() {
        assert_eq!([f64::MIN_POSITIVE, 0.001, 0.0].map(eighths), [1, 1, 0]);
    }

    #[test]
    fn a_bar_never_passes_its_scale() {
        assert_eq!([1.5, f64::INFINITY, -1.0, f64::NAN].map(eighths), [80, 80, 0, 0]);
    }

    #[test]
    fn a_bar_fills_its_row_from_its_first_cell() {
        let mut canvas = Canvas::new(6, 3).unwrap();
        Bar::new(Point::new(1, 1), 0.625, 4).draw(&mut canvas, 1, Role::Node);

        assert_eq!(canvas.lines(GlyphSet::Unicode).collect::<Vec<_>>(), ["      ", "      ", " ██▌  "]);
    }
}
