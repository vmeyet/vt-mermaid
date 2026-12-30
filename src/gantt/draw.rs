//! Draws a placement on a canvas under the gantt chart's title: lines, then bars over them, then texts.

use vt_canvas::{Canvas, Point, Symbol};

use super::layout::{Figure, Layout};
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    let below = |at: Point| Point::new(at.x, at.y + top);
    for line in &layout.lines {
        canvas.path(&[below(line.from), below(line.to)], line.kind, Role::Edge.into()).unwrap_or_default();
    }
    for bar in &layout.bars {
        match &bar.figure {
            Figure::Span(eighths) => canvas.fill_row(below(Point::new(0, bar.y)).y, eighths.clone(), bar.role.into()),
            Figure::Milestone(x) => canvas.symbol(below(Point::new(*x, bar.y)), Symbol::FilledDiamond, bar.role.into()),
        }
    }
    for text in &layout.texts {
        for (y, line) in (text.at.y..).zip(text.label.styled_lines()) {
            line.write(&mut canvas, below(Point::new(text.at.x, y)), text.width, text.role.into());
        }
    }
    Ok(canvas)
}
