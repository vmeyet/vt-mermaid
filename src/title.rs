use vt_canvas::{Canvas, Point, Rect, text_width};

use crate::cell::cell;
use crate::error::{Error, MAX_CELLS};
use crate::label::Label;
use crate::{Paint, Role};

/// A diagram's title over its drawing: its lines in the middle of the drawing, cut to the width allowed, and a row between
/// them and the drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Title<'a> {
    label: &'a Label,
    /// Columns its widest line shows.
    shown: u16,
    /// Rows it takes over the drawing, which starts this many rows down.
    pub(crate) rows: u16,
    /// The width of the drawing with it.
    pub(crate) width: u16,
}

impl<'a> Title<'a> {
    /// `title` over a drawing as wide and as high as `bounds`, no wider than `max_width`.
    pub(crate) fn over(title: &'a Label, bounds: Rect, max_width: u16) -> Self {
        let shown = title.width.min(max_width);
        let width = bounds.width.max(shown);
        let gap = u16::from(bounds.height > 0);
        Self { label: title, shown, rows: title.height().saturating_add(gap), width }
    }

    /// Writes it from the first row of `canvas` down.
    pub(crate) fn write(self, canvas: &mut Canvas<Paint>) {
        for (y, line) in (0..).zip(self.label.styled_lines()) {
            let shown = cell(text_width(line.text)).min(self.shown);
            line.write(canvas, Point::new((self.width - shown) / 2, y), shown, Role::Label.into());
        }
    }
}

/// A blank canvas for a drawing `width` by `height` under its title, the title written on it.
pub(crate) struct Titled {
    pub(crate) canvas: Canvas<Paint>,
    /// The row the drawing starts on.
    pub(crate) top: u16,
}

impl Titled {
    /// A canvas for a drawing `width` by `height` under `title`, no wider than `max_width`; too large over
    /// [`MAX_CELLS`].
    pub(crate) fn new(title: Option<&Label>, width: u16, height: u16, max_width: u16) -> Result<Self, Error> {
        let title = title.map(|title| Title::over(title, Rect::new(0, 0, width, height), max_width));
        let top = title.map_or(0, |title| title.rows);
        let (width, height) = (title.map_or(width, |title| title.width), height.saturating_add(top));
        let too_large = || Error::TooLarge { width: usize::from(width), height: usize::from(height), max_cells: MAX_CELLS };
        let mut canvas = Canvas::new(width, height).map_err(|_canvas_error| too_large())?;
        if let Some(title) = title {
            title.write(&mut canvas);
        }
        Ok(Self { canvas, top })
    }
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::markup::Markup;

    fn drawn(title: Title<'_>) -> Vec<String> {
        let mut canvas = Canvas::new(title.width, 1).unwrap();
        title.write(&mut canvas);
        canvas.lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn a_title_sits_in_the_middle_of_a_wider_drawing() {
        let label = Label::single_line("Title", Markup::None);
        let title = Title::over(&label, Rect::new(0, 0, 11, 2), 80);

        assert_eq!(title.width, 11);
        assert_eq!(drawn(title), ["   Title   "]);
    }

    #[test]
    fn each_line_of_a_title_sits_in_the_middle() {
        let label = Label::wrapped("A long<br>title", Markup::None);
        let Titled { canvas, top } = Titled::new(Some(&label), 11, 1, 80).unwrap();

        assert_eq!(top, 3);
        assert_eq!(canvas.lines(GlyphSet::Unicode).collect::<Vec<_>>(), ["  A long   ", "   title   ", "           ", "           "]);
    }

    #[test]
    fn a_title_leaves_a_row_between_it_and_the_drawing() {
        let label = Label::single_line("Title", Markup::None);

        assert_eq!(Title::over(&label, Rect::new(0, 0, 11, 2), 80).rows, 2);
    }

    #[test]
    fn a_title_wider_than_the_drawing_widens_it() {
        let label = Label::single_line("A long title", Markup::None);
        let title = Title::over(&label, Rect::new(0, 0, 4, 2), 80);

        assert_eq!(title.width, 12);
        assert_eq!(drawn(title), ["A long title"]);
    }

    #[test]
    fn a_title_wider_than_allowed_is_cut_to_the_width_allowed() {
        let label = Label::single_line("A long title", Markup::None);
        let title = Title::over(&label, Rect::new(0, 0, 4, 2), 8);

        assert_eq!(title.width, 8);
        assert_eq!(drawn(title), ["A long ⋯"]);
    }

    #[test]
    fn a_title_over_an_empty_drawing_takes_one_row() {
        let label = Label::single_line("Title", Markup::None);

        assert_eq!(Title::over(&label, Rect::new(0, 0, 0, 0), 80).rows, 1);
    }
}
