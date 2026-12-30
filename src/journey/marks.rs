//! The marks a score is drawn as: which it takes, whether they say it whole, how wide they are and their symbols.

use vt_canvas::{Canvas, Point, Symbol};

use crate::{Paint, Role};

/// The steps a score is drawn on, the top of mermaid's scale.
const TOP_SCORE: u16 = 5;

/// The half steps of the scale a score reaches, up to [`TOP_SCORE`], then a `+` for one over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marks {
    halves: u16,
    over: bool,
}

impl Marks {
    /// `score` rounded to the nearest half step, up when it is between two.
    pub(super) fn of(score: f64) -> Self {
        let halves = (1..=2 * TOP_SCORE).filter(|&half| score * 2.0 >= f64::from(half) - 0.5).fold(0, u16::max);
        Self { halves, over: score > f64::from(TOP_SCORE) }
    }

    /// Whether the marks of `score` alone tell it from any other.
    pub(super) fn say(score: f64) -> bool {
        (score * 2.0).fract() == 0.0 && (0.0..=f64::from(TOP_SCORE)).contains(&score)
    }

    /// A column for each step, reached or not, and one for the `+`.
    pub(super) fn width(self) -> u16 {
        TOP_SCORE + u16::from(self.over)
    }

    /// Draws the marks from `at` on.
    pub(super) fn draw(self, canvas: &mut Canvas<Paint>, at: Point) {
        let mark = |step: u16| Point::new(at.x + step, at.y);
        for step in 0..TOP_SCORE {
            let symbol = match self.halves.saturating_sub(2 * step) {
                0 => Symbol::SmallRing,
                1 => Symbol::SmallHalfDot,
                _ => Symbol::SmallDot,
            };
            canvas.symbol(mark(step), symbol, Role::Node.into());
        }
        if self.over {
            canvas.text(mark(TOP_SCORE), "+", Paint::from(Role::Node));
        }
    }
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;

    fn drawn(score: f64, glyphs: GlyphSet) -> String {
        let marks = Marks::of(score);
        let mut canvas = Canvas::new(marks.width(), 1).unwrap();
        marks.draw(&mut canvas, Point::new(0, 0));
        canvas.lines(glyphs).collect()
    }

    #[test]
    fn a_score_reaches_a_step_for_each_point_up_to_five_and_half_a_step_for_half_a_point() {
        let drawn = [0.0, 0.5, 3.0, 3.5, 4.5, 5.0].map(|score| drawn(score, GlyphSet::Unicode));

        assert_eq!(drawn, ["○○○○○", "◐○○○○", "●●●○○", "●●●◐○", "●●●●◐", "●●●●●"]);
    }

    #[test]
    fn a_score_between_two_halves_reaches_the_nearest_and_the_upper_from_the_middle() {
        let drawn = [0.2, 3.24, 3.25, 3.7, 3.75, 4.9].map(|score| drawn(score, GlyphSet::Unicode));

        assert_eq!(drawn, ["○○○○○", "●●●○○", "●●●◐○", "●●●◐○", "●●●●○", "●●●●●"]);
    }

    #[test]
    fn a_score_over_the_scale_reaches_every_step_and_more_and_one_under_it_none() {
        assert_eq!([5.1, 5.5, f64::INFINITY].map(|score| drawn(score, GlyphSet::Unicode)), ["●●●●●+"; 3]);
        assert_eq!([-2.0, f64::NEG_INFINITY].map(|score| drawn(score, GlyphSet::Unicode)), ["○○○○○", "○○○○○"]);
    }

    #[test]
    fn marks_have_an_ascii_form() {
        assert_eq!([3.0, 3.5, 7.0].map(|score| drawn(score, GlyphSet::Ascii)), ["***..", "***o.", "*****+"]);
    }

    #[test]
    fn marks_say_a_whole_score_or_a_half_on_the_scale_and_no_other() {
        assert!([-0.0, 0.0, 0.5, 1.0, 2.0, 3.0, 3.5, 4.0, 4.5, 5.0].into_iter().all(Marks::say));
        assert!(![0.4, 3.7, 4.999, -0.5, -1.0, 5.5, 6.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN].into_iter().any(Marks::say));
    }
}
