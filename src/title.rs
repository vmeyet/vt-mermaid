use vt_canvas::{Canvas, Point, Rect, text_width};

use crate::cell::cell;
use crate::error::{Error, MAX_CELLS};
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::{LongWords, Settings};
use crate::{Paint, Role};

/// Widest line of a title, however wide the drawing may be: a longer one is hard to read.
const MAX_COLUMNS: u16 = 80;

/// A title as written, a line ended at each `<br>`, wrapped to a drawing `max_width` wide.
pub(crate) fn label(title: &str, max_width: u16, long_words: LongWords) -> Label {
    Label::broken_as_written(title, Markup::None, Wrap::to(usize::from(max_width.min(MAX_COLUMNS)), long_words).tight())
}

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
    /// A canvas for a drawing `width` by `height` under `title`, wrapped as `settings` say; too large over [`MAX_CELLS`].
    pub(crate) fn new(title: Option<&str>, width: u16, height: u16, settings: Settings) -> Result<Self, Error> {
        let label = title.map(|title| label(title, settings.max_width, settings.long_words));
        let title = label.as_ref().map(|label| Title::over(label, Rect::new(0, 0, width, height), settings.max_width));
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
        let Titled { canvas, top } = Titled::new(Some("A long<br>title"), 11, 1, Settings::new(80)).unwrap();

        assert_eq!(top, 3);
        assert_eq!(canvas.lines(GlyphSet::Unicode).collect::<Vec<_>>(), ["  A long   ", "   title   ", "           ", "           "]);
    }

    #[test]
    fn a_title_wraps_to_the_width_allowed_and_to_80_columns_at_most() {
        let lines = |title: &str, max_width| label(title, max_width, LongWords::Break).lines;
        let two_words = |columns: usize| format!("{} b", "a".repeat(columns - 2));

        assert_eq!(lines("The plan for next year", 13), ["The plan for", "next year"]);
        assert_eq!((lines(&two_words(80), 200).len(), lines(&two_words(81), 200).len()), (1, 2));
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
