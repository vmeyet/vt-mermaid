//! Draws a placement on a canvas under the journey's title: texts, then scales.

use vt_canvas::{Canvas, Point, Symbol};

use super::diagram::TOP_SCORE;
use super::layout::{Layout, Scale, Text};
use crate::cell::cell;
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    for text in &layout.texts {
        write(&mut canvas, text, top);
    }
    for scale in &layout.scales {
        mark(&mut canvas, *scale, top);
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

/// Each step of `scale`, `top` rows down, reached or not, then the `+` of a score over it.
fn mark(canvas: &mut Canvas<Paint>, scale: Scale, top: u16) {
    let at = |step: u16| Point::new(scale.at.x + step, scale.at.y + top);
    for step in 0..TOP_SCORE {
        let symbol = if step < scale.marks.reached { Symbol::SmallDot } else { Symbol::SmallRing };
        canvas.symbol(at(step), symbol, Role::Node.into());
    }
    if scale.marks.over {
        canvas.text(at(TOP_SCORE), "+", Paint::from(Role::Node));
    }
}
