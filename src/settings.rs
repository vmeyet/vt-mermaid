//! How a diagram is drawn, beyond its source.

use crate::error::{MAX_STEPS, MAX_WIDTH};
use crate::style::Style;

/// What becomes of a word longer than a line of its label.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LongWords {
    /// The word goes on as many lines as it takes, so all of it is drawn.
    #[default]
    Break,
    /// The word keeps one line and is cut where the line ends, so the node stays small.
    Cut,
}

/// Whether the colours and lines a source's styles ask for (`classDef`, `style`, `linkStyle`, a `box`'s or a `rect`'s colour) are drawn.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Styles {
    /// Cells carry the colours the styles ask for, and lines are heavy or dashed where they say.
    #[default]
    Drawn,
    /// Every part is drawn without the colours and lines styles set, its cells carrying their role alone; the styling
    /// statements still count, so `style Z …` still makes node `Z` and a `linkStyle` past the last edge is still refused.
    Ignored,
}

impl Styles {
    /// The style `read` gives where styles are drawn; none where they are ignored, without calling `read`.
    pub(crate) fn drawn(self, read: impl FnOnce() -> Style) -> Style {
        match self {
            Self::Drawn => read(),
            Self::Ignored => Style::default(),
        }
    }
}

/// How [`render_with`](crate::render_with) draws a diagram.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// The most columns the drawing may take; over [`MAX_WIDTH`], [`MAX_WIDTH`].
    pub max_width: u16,
    /// What becomes of a word longer than a line of a node's label.
    pub long_words: LongWords,
    /// The most steps a graph's layout and routing, or a gantt chart's walk over excluded days, may take, as
    /// [`MAX_STEPS`] counts them, before the drawing is refused as [`TooComplex`](crate::Error::TooComplex); over [`MAX_STEPS`], [`MAX_STEPS`].
    ///
    /// A host that cannot interrupt a call sets it lower to bound how long the call takes.
    pub max_steps: usize,
    /// Whether the source's styles are drawn.
    pub styles: Styles,
}

impl Settings {
    /// A drawing at most `max_width` columns wide, and never more than [`MAX_WIDTH`], long words broken, routed
    /// within [`MAX_STEPS`], its styles drawn.
    pub const fn new(max_width: u16) -> Self {
        Self { max_width, long_words: LongWords::Break, max_steps: MAX_STEPS, styles: Styles::Drawn }.clamped()
    }

    /// The same with long words drawn as `long_words` says.
    pub const fn long_words(self, long_words: LongWords) -> Self {
        Self { long_words, ..self }
    }

    /// The same with the source's styles drawn or ignored as `styles` says.
    pub const fn styles(self, styles: Styles) -> Self {
        Self { styles, ..self }
    }

    /// The same refused once it takes over `max_steps` steps, and never more than [`MAX_STEPS`].
    pub const fn max_steps(self, max_steps: usize) -> Self {
        Self { max_steps, ..self }.clamped()
    }

    /// The same with `max_width` and `max_steps` brought down to their limits, as they are public fields.
    pub(crate) const fn clamped(self) -> Self {
        Self {
            max_width: if self.max_width > MAX_WIDTH { MAX_WIDTH } else { self.max_width },
            max_steps: if self.max_steps > MAX_STEPS { MAX_STEPS } else { self.max_steps },
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_up_to_the_canvas_limit_is_kept_and_one_over_it_brought_down_to_it() {
        assert_eq!(Settings::new(MAX_WIDTH).max_width, MAX_WIDTH);
        assert_eq!(Settings::new(MAX_WIDTH + 1).max_width, MAX_WIDTH);
        assert_eq!(Settings::new(u16::MAX).max_width, MAX_WIDTH);
    }

    #[test]
    fn styles_drawn_read_the_style_and_styles_ignored_never_do() {
        let red = Style { fill: Some(crate::Rgb::new(255, 0, 0)), ..Style::default() };

        assert_eq!(Styles::Drawn.drawn(|| red), red);
        assert_eq!(Styles::Ignored.drawn(|| unreachable!("an ignored style is never read")), Style::default());
    }

    #[test]
    fn steps_up_to_the_routing_limit_are_kept_and_more_brought_down_to_it() {
        assert_eq!(Settings::new(80).max_steps, MAX_STEPS);
        assert_eq!(Settings::new(80).max_steps(1_000).max_steps, 1_000);
        assert_eq!(Settings::new(80).max_steps(MAX_STEPS + 1).max_steps, MAX_STEPS);
    }
}
