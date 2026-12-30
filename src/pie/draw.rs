//! Draws a placement on a canvas under the pie chart's title: texts, then bars.

use vt_canvas::{Canvas, Point};

use super::layout::Layout;
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    for text in &layout.texts {
        for (y, line) in (text.at.y + top..).zip(text.label.styled_lines()) {
            line.write(&mut canvas, Point::new(text.at.x, y), text.label.width, Role::Label.into());
        }
    }
    for slice in &layout.bars {
        slice.bar.draw(&mut canvas, top, slice.role);
    }
    Ok(canvas)
}
