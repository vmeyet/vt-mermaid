//! Where each part of a pie chart goes: a row per slice, its label, its bar, its percentage and its value in columns.

use vt_canvas::Point;

use super::diagram::{Diagram, Slice};
use crate::Role;
use crate::bar::Bar;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::settings::Settings;

/// Longest bar: longer, a slice's percentage stands far from its label.
const MAX_BAR: u16 = 20;
/// Widest line of a label, however wide the drawing may be: a longer one is hard to read.
const MAX_COLUMNS: u16 = 80;
/// Columns between two columns.
const GAP: u16 = 2;
/// Columns a label's further lines stand in from its first, so that none reads as another slice.
const HANG: u16 = 2;

/// How much the bars and the labels give up to fit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fit {
    /// Shortest the largest slice's bar gets before labels wrap.
    min_bar: u16,
    /// Columns of the longest word kept whole where a line is narrower.
    word: usize,
}

impl Fit {
    /// Every fit, the easiest to read first: words whole, then broken where that leaves the bars longer, then both.
    pub(super) const ALL: [Self; 4] =
        [Self { min_bar: 8, word: 30 }, Self { min_bar: 3, word: 30 }, Self { min_bar: 8, word: 10 }, Self { min_bar: 3, word: 10 }];
}

/// What a placement draws, each part where it goes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) texts: Vec<Text>,
    pub(super) bars: Vec<SliceBar>,
}

/// A label's lines from `at` down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SliceBar {
    pub(super) bar: Bar,
    pub(super) role: Role,
}

impl Layout {
    /// `diagram` with the labels on one line where that leaves the bars the least `fit` gives them, else wrapped to the
    /// columns left; too wide when a word kept whole takes more.
    pub(super) fn new(diagram: &Diagram, fit: Fit, settings: Settings) -> Result<Self, Error> {
        if diagram.slices.is_empty() {
            return Ok(Self::default());
        }
        let percents = widest(diagram.slices.iter().map(|slice| whole(&slice.percent)));
        let values = widest(diagram.slices.iter().filter_map(|slice| slice.value.as_deref()).map(whole));
        let after_bars = GAP + percents + if values > 0 { GAP + values } else { 0 };
        let labels = labels(diagram, settings.max_width.saturating_sub(GAP + fit.min_bar + after_bars), fit.word, settings);
        let before_bars = widest(labels.iter().cloned()) + GAP;
        let least = before_bars + fit.min_bar + after_bars;
        if least > settings.max_width {
            return Err(Error::TooWide { width: usize::from(least), max_width: usize::from(settings.max_width) });
        }
        let bar = MAX_BAR.min(settings.max_width - before_bars - after_bars);
        let percents_end = before_bars + bar + GAP + percents;
        let columns = Columns { bars_x: before_bars, bar, percents_end, values_x: percents_end + GAP };
        Ok(Self { width: before_bars + bar + after_bars, ..columns.placed(diagram, labels) })
    }
}

/// Where each column starts or ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Columns {
    bars_x: u16,
    /// Columns of the largest slice's bar.
    bar: u16,
    /// Percentages end here, so that their points are in one column.
    percents_end: u16,
    values_x: u16,
}

impl Columns {
    /// Each slice under the last line of the one before, its bar and its figures beside its label's first line.
    fn placed(self, diagram: &Diagram, labels: Vec<Label>) -> Layout {
        let mut layout = Layout::default();
        let mut y: u16 = 0;
        for (slice, label) in diagram.slices.iter().zip(labels) {
            let below = y.saturating_add(label.height());
            layout.texts.push(Text { label, at: Point::new(0, y) });
            layout.texts.extend(self.figures(slice, y));
            layout.bars.push(SliceBar { bar: Bar::new(Point::new(self.bars_x, y), slice.length, self.bar), role: slice.role });
            y = below;
        }
        Layout { height: y, ..layout }
    }

    /// The percentage of `slice`, then its value if it shows one, on row `y`.
    fn figures(self, slice: &Slice, y: u16) -> impl Iterator<Item = Text> {
        let percent = whole(&slice.percent);
        let percent = Text { at: Point::new(self.percents_end - percent.width, y), label: percent };
        let value = slice.value.as_deref().map(|value| Text { label: whole(value), at: Point::new(self.values_x, y) });
        std::iter::once(percent).chain(value)
    }
}

/// Each slice's label on lines of at most `columns`, but for a longer word.
fn labels(diagram: &Diagram, columns: u16, word: usize, settings: Settings) -> Vec<Label> {
    let wrap = |columns: u16| {
        let columns = usize::from(columns);
        Wrap { columns, word: columns.max(word), long_words: settings.long_words }
    };
    let label =
        |slice: &Slice| Label::hanging(|columns| Label::wrapped_as_written(&slice.label, wrap(columns)), columns.min(MAX_COLUMNS), HANG);
    diagram.slices.iter().map(label).collect()
}

fn whole(text: &str) -> Label {
    Label::whole_line(text)
}

fn widest(labels: impl Iterator<Item = Label>) -> u16 {
    labels.map(|label| label.width).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    /// Two slices whose longest label is `label`, and whose figures take 7 columns with the gap before them.
    fn placed(label: &str, fit: Fit, max_width: u16) -> Result<Layout, Error> {
        let diagram = Diagram::read(&source::prepare(&format!("pie\n\"{label}\": 3\n\"b\": 1"))).unwrap();
        Layout::new(&diagram, fit, Settings::new(max_width))
    }

    /// The columns the largest slice's bar starts on and takes.
    fn bar(layout: &Layout) -> (u16, u32) {
        (layout.bars[0].bar.at.x, layout.bars[0].bar.eighths / 8)
    }

    #[test]
    fn bars_take_20_columns_and_shrink_to_8_before_a_label_wraps() {
        let label = "ten chars.";
        let rows = |width| placed(label, Fit::ALL[0], width).map(|layout| (bar(&layout), layout.height)).unwrap();

        assert_eq!((rows(200), rows(39)), (((12, 20), 2), ((12, 20), 2)));
        assert_eq!((rows(38), rows(27)), (((12, 19), 2), ((12, 8), 2)));
        assert_eq!(rows(26), ((10, 9), 3));
    }

    #[test]
    fn a_label_s_further_lines_stand_in_from_its_first_and_its_bar_beside_that_one() {
        let layout = placed("one two three", Fit::ALL[0], 25).unwrap();

        assert_eq!(layout.texts[0].label.lines, ["one", "  two", "  three"]);
        assert_eq!(layout.bars.iter().map(|slice| slice.bar.at.y).collect::<Vec<_>>(), [0, 3]);
    }

    #[test]
    fn percentages_end_in_one_column() {
        let layout = placed("a", Fit::ALL[0], 80).unwrap();
        let ends = |start: &str| {
            let text = layout.texts.iter().find(|text| text.label.lines[0] == start).unwrap();
            text.at.x + text.label.width
        };

        assert_eq!((ends("75.0%"), ends("25.0%")), (layout.width, layout.width));
    }

    #[test]
    fn a_word_is_kept_whole_beside_shorter_bars_before_it_is_broken() {
        let word = "x".repeat(28);

        assert_eq!(placed(&word, Fit::ALL[0], 44), Err(Error::TooWide { width: 45, max_width: 44 }));
        assert!(placed(&word, Fit::ALL[0], 45).is_ok());
        assert_eq!(placed(&word, Fit::ALL[1], 39), Err(Error::TooWide { width: 40, max_width: 39 }));
        assert!(placed(&word, Fit::ALL[3], 24).is_ok());
    }

    #[test]
    fn a_label_takes_80_columns_at_most() {
        assert_eq!(placed(&"word ".repeat(40), Fit::ALL[0], 1000).unwrap().height, 4);
    }
}
