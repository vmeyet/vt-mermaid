//! Draws a placement on a canvas under the timeline's title: boxes, lines, the axis's head, then texts.

use vt_canvas::{Canvas, Corner, Direction, LineKind, Point, Rect, Tip, text_width};

use super::layout::{Align, Layout, Text};
use crate::error::{Error, MAX_CELLS};
use crate::label::Label;
use crate::title::Title;
use crate::{Paint, Role};

/// Draws `layout` under `title`, cut to `max_width`.
pub(super) fn draw(layout: &Layout, title: Option<&Label>, max_width: u16) -> Result<Canvas<Paint>, Error> {
    let title = title.map(|title| Title::over(title, Rect::new(0, 0, layout.width, layout.height), max_width));
    let top = title.map_or(0, |title| title.rows);
    let (width, height) = (title.map_or(layout.width, |title| title.width), layout.height.saturating_add(top));
    let too_large = || Error::TooLarge { width: usize::from(width), height: usize::from(height), max_cells: MAX_CELLS };
    let mut canvas = Canvas::new(width, height).map_err(|_canvas_error| too_large())?;
    let below = |at: Point| Point::new(at.x, at.y + top);
    if let Some(title) = title {
        title.write(&mut canvas);
    }
    for rect in &layout.boxes {
        canvas.frame(Rect { y: rect.y + top, ..*rect }, LineKind::Light, Corner::Rounded, Role::Node.into());
    }
    for line in &layout.lines {
        let (from, to) = (below(line.from), below(line.to));
        if from.y == to.y {
            canvas.horizontal(from.y, from.x, to.x, line.kind, line.role.into());
        } else {
            canvas.vertical(from.x, from.y, to.y, line.kind, line.role.into());
        }
    }
    if let Some(tip) = layout.tip {
        canvas.tip(below(tip), Direction::Right, Tip::Arrow, Role::Edge.into());
    }
    for text in &layout.texts {
        write(&mut canvas, text, top);
    }
    Ok(canvas)
}

/// Each line of `text`, `top` rows down, cut to its width.
fn write(canvas: &mut Canvas<Paint>, text: &Text, top: u16) {
    let width = text.label.width.min(text.width);
    for (row, line) in (text.at.y + top..).zip(text.label.styled_lines()) {
        let shown = u16::try_from(text_width(line.text)).unwrap_or(u16::MAX).min(width);
        let x = match text.align {
            Align::Left => text.at.x,
            Align::Centre => text.at.x + (text.width - shown) / 2,
        };
        line.write(canvas, Point::new(x, row), width, text.role.into());
    }
}
