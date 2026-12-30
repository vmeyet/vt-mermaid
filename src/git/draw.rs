//! Draws a placement on a canvas under the git graph's title: links in order, then commits over them, then texts.

use vt_canvas::{Canvas, Direction, Point, Symbol, Tip};

use super::layout::{Layout, Mark};
use super::parse::CommitType;
use crate::Paint;
use crate::error::Error;
use crate::settings::Settings;
use crate::title::Titled;

/// Draws `layout` under `title`, wrapped as `settings` say.
pub(super) fn draw(layout: &Layout, title: Option<&str>, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let Titled { mut canvas, top } = Titled::new(title, layout.width, layout.height, settings)?;
    let below = |at: Point| Point::new(at.x, at.y + top);
    for route in &layout.routes {
        for (stretch, role) in route.points.map(below).windows(2).zip(route.roles) {
            canvas.path(stretch, route.kind, role.into()).unwrap_or_default();
        }
    }
    for commit in &layout.commits {
        figure(&mut canvas, below(commit.at), *commit);
    }
    for text in &layout.texts {
        if let Some(line) = text.label.first_line() {
            line.write(&mut canvas, below(text.at), text.width, text.role.into());
        }
    }
    Ok(canvas)
}

/// `commit` at `at`: a dot, a ringed dot for a merge, a diamond highlighted, a cross reversed.
fn figure(canvas: &mut Canvas<Paint>, at: Point, commit: Mark) {
    let paint = commit.role.into();
    match commit.kind {
        CommitType::Normal | CommitType::CherryPick => canvas.symbol(at, Symbol::SmallDot, paint),
        CommitType::Merge => canvas.symbol(at, Symbol::RingedDot, paint),
        CommitType::Highlight => canvas.symbol(at, Symbol::FilledDiamond, paint),
        CommitType::Reverse => canvas.tip(at, Direction::Right, Tip::Cross, paint),
    }
}
