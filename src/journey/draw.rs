//! Draws a placement on a canvas under the journey's title: texts, then scales.

use vt_canvas::{Canvas, Point};

use super::layout::{Layout, Text};
use crate::Paint;
use crate::cell::cell;
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    for text in &layout.texts {
        write(&mut canvas, text, top);
    }
    for scale in &layout.scales {
        scale.marks.draw(&mut canvas, Point::new(scale.at.x, scale.at.y + top));
    }
    Ok(canvas)
}

/// Each line of `text`, `top` rows down.
fn write(canvas: &mut Canvas<Paint>, text: &Text, top: u16) {
    for (row, line) in text.label.styled_lines().enumerate() {
        let hang = if row == 0 { 0 } else { text.hang };
        let at = Point::new(text.at.x + hang, text.at.y + top + cell(row));
        line.write(canvas, at, text.label.width, text.role.into());
    }
}
