//! Draws a placement on a canvas under the timeline's title: boxes, lines, the axis's head, then texts.

use vt_canvas::{Canvas, Corner, Direction, LineKind, Point, Rect, Tip, text_width};

use super::layout::{Align, Boxed, Layout, Text};
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    let below = |at: Point| Point::new(at.x, at.y + top);
    for Boxed { area, role } in &layout.boxes {
        canvas.frame(Rect { y: area.y + top, ..*area }, LineKind::Light, Corner::Rounded, (*role).into());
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
