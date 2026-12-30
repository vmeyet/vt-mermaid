//! Draws a placement on a canvas under the journey's title: texts, then dots.

use vt_canvas::{Canvas, Point, Symbol};

use super::layout::{DOT_STEP, Dots, Layout, MAX_COLUMNS, Text};
use crate::cell::cell;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::markup::Markup;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};

/// Draws `layout` under `title`, wrapped as the other texts.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let wrap = Wrap::to(usize::from(settings.max_width.min(MAX_COLUMNS)), settings.long_words).tight();
    let title = title.map(|title| Label::broken_as_written(title, Markup::None, wrap));
    let Titled { mut canvas, top } = Titled::new(title.as_ref(), layout.width, layout.height, settings.max_width)?;
    for text in &layout.texts {
        write(&mut canvas, text, top);
    }
    for dots in &layout.dots {
        mark(&mut canvas, *dots, top);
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

/// Each of `dots`, `top` rows down, then the `+` of a score over the scale.
fn mark(canvas: &mut Canvas<Paint>, dots: Dots, top: u16) {
    let at = |index: u16| Point::new(dots.at.x + index * DOT_STEP, dots.at.y + top);
    for index in 0..dots.marks.dots {
        canvas.symbol(at(index), Symbol::Dot, Role::Node.into());
    }
    if dots.marks.over {
        canvas.text(at(dots.marks.dots), "+", Paint::from(Role::Node));
    }
}
