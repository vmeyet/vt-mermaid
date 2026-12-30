//! Text cut into the lines it is drawn on: where the source breaks it, then wrapped at spaces.

pub(crate) mod icon;

use std::ops::Range;

use vt_canvas::{Canvas, Emphasis, Point, text_width};

use crate::cell::cell;
use crate::markup::{Mark, Marked, Markup};
use crate::settings::LongWords;
use crate::{Paint, Role};

/// Widest line of a wrapped label: longer text wraps at spaces, a longer word goes on as many lines as it takes.
const MAX_WRAPPED_COLUMNS: usize = 30;
/// Widest one-line label: an edge's or a group's.
const MAX_LINE_COLUMNS: usize = 60;
/// Characters a long word is best cut after.
const SEPARATORS: [char; 8] = ['.', '/', '-', '_', ':', ',', '=', '&'];

/// Text drawn in a node or on an edge, already cut into the lines it is drawn on, its markup left out.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct Label {
    pub(crate) lines: Vec<String>,
    /// Columns of the widest line, at most the label kind's limit.
    pub(crate) width: u16,
    /// Where its markup marks its lines, in order, for drawing them with their emphasis or as code; the rest is plain.
    pub(crate) markings: Vec<Marking>,
}

/// An item of a list, drawn for a role of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) text: String,
    pub(crate) role: Role,
}

/// Bytes of one of a label's lines drawn with the same mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Marking {
    pub(crate) line: usize,
    pub(crate) bytes: Range<usize>,
    pub(crate) mark: Mark,
}

impl Marking {
    fn moved(&self, bytes: usize) -> Self {
        Self { bytes: self.bytes.start + bytes..self.bytes.end + bytes, ..self.clone() }
    }

    /// The same, ending at byte `end` of its line at the latest; none when it starts there or past it.
    fn cut(&self, end: usize) -> Option<Self> {
        (self.bytes.start < end).then(|| Self { bytes: self.bytes.start..self.bytes.end.min(end), ..self.clone() })
    }
}

/// One of a label's lines and its markings, in order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Line<'a> {
    pub(crate) text: &'a str,
    markings: &'a [Marking],
}

impl<'a> Line<'a> {
    /// Each of its characters with its mark, read in one pass over its markings.
    fn marked_characters(self) -> impl Iterator<Item = (char, Mark)> + use<'a> {
        let mut markings = self.markings.iter().peekable();
        self.text.char_indices().map(move |(byte, character)| {
            while markings.next_if(|marking| marking.bytes.end <= byte).is_some() {}
            let mark = markings.peek().filter(|marking| marking.bytes.contains(&byte)).map_or_else(Mark::default, |marking| marking.mark);
            (character, mark)
        })
    }

    /// Writes the line from `at` as [`Canvas::text_cut`] does, then its markings over it with their emphasis or
    /// as code, up to the ellipsis when the line is cut.
    pub(crate) fn write(self, canvas: &mut Canvas<Paint>, at: Point, max_width: u16, paint: Paint) {
        canvas.text_cut(at, self.text, max_width, paint);
        let room = usize::from(max_width.min(canvas.width().saturating_sub(at.x)));
        let shown = if text_width(self.text) <= room { room } else { room.saturating_sub(1) };
        let (mut column, mut byte) = (0, 0);
        for marking in self.markings {
            column += text_width(&self.text[byte..marking.bytes.start]);
            byte = marking.bytes.start;
            let Some(left) = shown.checked_sub(column).filter(|&left| left > 0) else { break };
            let x = at.x.saturating_add(u16::try_from(column).unwrap_or(u16::MAX));
            canvas.text(Point::new(x, at.y), within(&self.text[marking.bytes.clone()], left), style(marking.mark, paint));
        }
    }
}

/// How text marked `mark` is written in `paint`: a role of its own keeps the colours.
fn style(mark: Mark, paint: Paint) -> vt_canvas::Style<Paint> {
    let role = mark.role.unwrap_or(paint.role);
    vt_canvas::Style { role: Paint { role, ..paint }, emphasis: mark.emphasis }
}

/// How a label's text is cut into lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wrap {
    /// Columns of the widest line.
    pub(crate) columns: usize,
    /// Columns of the widest word that keeps its line whole, however narrow the lines.
    pub(crate) word: usize,
    pub(crate) long_words: LongWords,
}

impl Wrap {
    /// Lines as wide as a label gets, [`MAX_WRAPPED_COLUMNS`].
    pub(crate) const fn wide(long_words: LongWords) -> Self {
        Self { columns: MAX_WRAPPED_COLUMNS, word: MAX_WRAPPED_COLUMNS, long_words }
    }

    /// The same with lines of at most `columns`, never wider than a wide one's.
    pub(crate) fn narrowed(self, columns: usize) -> Self {
        Self { columns: columns.min(MAX_WRAPPED_COLUMNS), ..self }
    }

    /// Lines of at most `columns`, as wide as that may be; a word keeps its line while it is no wider than the lines
    /// or a wide label's.
    pub(crate) fn to(columns: usize, long_words: LongWords) -> Self {
        Self { columns, word: columns.max(MAX_WRAPPED_COLUMNS), long_words }
    }

    /// The same with no word wider than the lines kept whole.
    pub(crate) fn tight(self) -> Self {
        Self { word: self.columns, ..self }
    }

    /// The words of `line`, each too wide one broken into pieces, or whole for the drawing to cut.
    fn words(self, line: &str) -> Vec<String> {
        let words = line.split(' ');
        match self.long_words {
            LongWords::Break => words.flat_map(|word| pieces(word, self.word.max(1))).collect(),
            LongWords::Cut => words.map(str::to_owned).collect(),
        }
    }
}

impl Label {
    /// Lines break where the source asks (`<br>`), wrap at spaces past [`MAX_WRAPPED_COLUMNS`] and inside a word
    /// longer than that.
    pub(crate) fn wrapped(text: &str, markup: Markup) -> Self {
        Self::wrapped_as(text, markup, Wrap::wide(LongWords::Break))
    }

    /// Lines break where the source asks and wrap at spaces past the columns of `wrap`; a word keeps its line while
    /// it is no wider than the word `wrap` allows, then is broken over lines, or keeps one line the drawing cuts, as
    /// `wrap` says.
    pub(crate) fn wrapped_as(text: &str, markup: Markup, wrap: Wrap) -> Self {
        Self::filling(&unwrapped(text, markup), wrap)
    }

    /// The lines of `marked`, wrapped as `wrap` says.
    fn filling(marked: &Marked, wrap: Wrap) -> Self {
        let lines: Vec<String> =
            explicit_lines(&marked.text).iter().flat_map(|line| filled(wrap.words(line).into_iter(), wrap.columns)).collect();
        Self::new(lines, wrap.word.max(1).max(wrap.columns), marked)
    }

    /// One line: the source's line breaks become spaces.
    pub(crate) fn single_line(text: &str, markup: Markup) -> Self {
        let marked = unwrapped(text, markup);
        Self::new(vec![explicit_lines(&marked.text).join(" ")], MAX_LINE_COLUMNS, &marked)
    }

    /// An edge's label: one line as [`Label::single_line`] makes it, none when it draws nothing, as with text that is
    /// only an icon left out.
    pub(crate) fn on_edge(text: &str, markup: Markup) -> Option<Self> {
        (!text.is_empty()).then(|| Self::single_line(text, markup)).filter(|label| label.width > 0)
    }

    /// The same on lines wrapped at spaces past the columns of `wrap`.
    pub(crate) fn rewrapped(&self, wrap: Wrap) -> Self {
        let characters = self.styled_lines().enumerate().flat_map(|(index, line)| {
            let end = (index + 1 < self.lines.len()).then(|| (' ', Mark::default()));
            line.marked_characters().chain(end)
        });
        let (text, marks) = characters.unzip();
        Self::filling(&Marked { text, marks }, wrap)
    }

    /// One line as written, only its markup left out.
    pub(crate) fn as_written(text: &str, markup: Markup) -> Self {
        let marked = marked(text, markup);
        Self::new(vec![marked.text.clone()], MAX_LINE_COLUMNS, &marked)
    }

    /// One line as written, as wide as it is.
    pub(crate) fn whole_line(text: &str) -> Self {
        Self::new(vec![text.to_owned()], usize::MAX, &marked(text, Markup::None))
    }

    /// Text as written, markup, quotes and `<br>` included, its spaces collapsed, wrapped as `wrap` says.
    pub(crate) fn wrapped_as_written(text: &str, wrap: Wrap) -> Self {
        Self::filling(&marked(text, Markup::None), wrap)
    }

    /// The same with a line ended at each `<br>` and the emphasis `markup` writes read.
    pub(crate) fn broken_as_written(text: &str, markup: Markup, wrap: Wrap) -> Self {
        Self::filling(&marked(&with_breaks_as_line_ends(text), markup), wrap)
    }

    /// `items` as written on lines of a list, a comma after each but the last: a line ends between two items, or inside one
    /// wider than the lines of `wrap`. Each item is drawn for its role, the commas for the label's.
    pub(crate) fn listed(items: &[Item], wrap: Wrap) -> Self {
        let roles: Vec<Option<Role>> = items.iter().map(|item| Some(item.role)).collect();
        let last = items.len().saturating_sub(1);
        let item = |(index, item): (usize, &Item)| {
            let line = explicit_lines(&with_breaks_as_line_ends(&item.text)).join(" ");
            if index < last { format!("{line},") } else { line }
        };
        let items: Vec<String> = items.iter().enumerate().map(item).collect();
        let marks = items.iter().zip(roles).enumerate().flat_map(|(index, (item, role))| {
            let comma = usize::from(index < last);
            let named = std::iter::repeat_n(Mark { role, ..Mark::default() }, item.chars().count() - comma);
            named.chain(std::iter::repeat_n(Mark::default(), 2 * comma))
        });
        let marked = Marked { text: items.join(" "), marks: marks.collect() };
        let pieces = |item: &String| if text_width(item) > wrap.columns { wrap.words(item) } else { vec![item.clone()] };
        Self::new(filled(items.iter().flat_map(pieces), wrap.columns), wrap.word.max(wrap.columns), &marked)
    }

    /// What `wrapped` makes of a text at `columns`, its lines after the first `hang` columns further right when there are
    /// several, so that none reads as another row.
    pub(crate) fn hanging(wrapped: impl Fn(u16) -> Self, columns: u16, hang: u16) -> Self {
        let label = wrapped(columns);
        if label.height() < 2 {
            return label;
        }
        wrapped(columns.saturating_sub(hang)).indented_after_first(hang)
    }

    fn indented_after_first(&self, columns: u16) -> Self {
        let indent = " ".repeat(usize::from(columns));
        let lines: Vec<String> =
            self.lines.iter().enumerate().map(|(line, text)| if line == 0 { text.clone() } else { format!("{indent}{text}") }).collect();
        let shown = |(line, text): (usize, &String)| cell(text_width(text)).min(self.width + if line == 0 { 0 } else { columns });
        let width = lines.iter().enumerate().map(shown).max().unwrap_or(0);
        let markings = self.markings.iter().map(|marking| if marking.line == 0 { marking.clone() } else { marking.moved(indent.len()) });
        Self { width, markings: markings.collect(), lines }
    }

    /// The lines of `labels`, one label under the other.
    pub(crate) fn stacked(labels: impl IntoIterator<Item = Self>) -> Self {
        let mut stack = Self::default();
        for label in labels {
            let below = stack.lines.len();
            stack.width = stack.width.max(label.width);
            stack.markings.extend(label.markings.into_iter().map(|marking| Marking { line: below + marking.line, ..marking }));
            stack.lines.extend(label.lines);
        }
        stack
    }

    /// The lines of `columns` side by side, each padded to its column's width in `widths` and `gap` apart, their
    /// spaces at the end left out.
    pub(crate) fn beside(columns: &[Self], widths: &[usize], gap: &str) -> Self {
        let cells: Vec<Vec<Line<'_>>> = columns.iter().map(|column| column.styled_lines().collect()).collect();
        let height = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut lines = Vec::with_capacity(height);
        let mut markings = Vec::new();
        for line in 0..height {
            let mut text = String::new();
            let mut line_markings = Vec::new();
            for (index, (column, &width)) in cells.iter().zip(widths).enumerate() {
                if index > 0 {
                    text.push_str(gap);
                }
                let cell = column.get(line).copied().unwrap_or_default();
                line_markings.extend(cell.markings.iter().map(|marking| Marking { line, ..marking.moved(text.len()) }));
                text.push_str(cell.text);
                text.push_str(&" ".repeat(width.saturating_sub(text_width(cell.text))));
            }
            let text = text.trim_end();
            markings.extend(line_markings.iter().filter_map(|marking| marking.cut(text.len())));
            lines.push(text.to_owned());
        }
        let widest = lines.iter().map(|line| text_width(line)).max().unwrap_or(0);
        Self { lines, width: u16::try_from(widest).unwrap_or(u16::MAX), markings }
    }

    /// The same with the last `bytes` of its last line, which no marking covers, left out.
    pub(crate) fn without_end(&self, bytes: usize) -> Self {
        let mut lines = self.lines.clone();
        if let Some(last) = lines.last_mut() {
            last.truncate(last.len().saturating_sub(bytes));
        }
        Self { lines, ..self.clone() }
    }

    /// The same with `end` after its last line, which keeps the columns it shows.
    pub(crate) fn followed_by(&self, end: &str) -> Self {
        let mut lines = self.lines.clone();
        let last = lines.pop().unwrap_or_default();
        let shown = u16::try_from(text_width(&last)).unwrap_or(u16::MAX).min(self.width);
        lines.push(format!("{last}{end}"));
        Self { lines, width: self.width.max(shown + u16::try_from(text_width(end)).unwrap_or(u16::MAX)), ..self.clone() }
    }

    /// The same with a space before and after each line.
    pub(crate) fn padded(&self) -> Self {
        Self {
            lines: self.lines.iter().map(|line| format!(" {line} ")).collect(),
            width: self.width.saturating_add(2),
            markings: self.markings.iter().map(|marking| marking.moved(1)).collect(),
        }
    }

    /// The same with every line in bold and no other mark, for a label drawn as written.
    pub(crate) fn bold(&self) -> Self {
        let bold = Mark { emphasis: Emphasis::BOLD, role: None };
        let lines = self.lines.iter().enumerate().filter(|(_, text)| !text.is_empty());
        Self { markings: lines.map(|(line, text)| Marking { line, bytes: 0..text.len(), mark: bold }).collect(), ..self.clone() }
    }

    /// Each line with its markings, to write it.
    pub(crate) fn styled_lines(&self) -> impl Iterator<Item = Line<'_>> {
        self.lines.iter().enumerate().map(|(index, text)| {
            let start = self.markings.partition_point(|marking| marking.line < index);
            let end = self.markings.partition_point(|marking| marking.line <= index);
            Line { text, markings: &self.markings[start..end] }
        })
    }

    pub(crate) fn first_line(&self) -> Option<Line<'_>> {
        self.styled_lines().next()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }

    pub(crate) fn height(&self) -> u16 {
        u16::try_from(self.lines.len()).unwrap_or(u16::MAX)
    }

    fn new(lines: Vec<String>, max_width: usize, marked: &Marked) -> Self {
        let widest = lines.iter().map(|line| text_width(line)).max().unwrap_or(0).min(max_width);
        let marks = line_marks(&lines, marked);
        let starts = lines.iter().scan(0, |taken, line| {
            let start = *taken;
            *taken += line.chars().count();
            Some(start)
        });
        let markings = lines
            .iter()
            .zip(starts)
            .enumerate()
            .flat_map(|(line, (text, start))| markings_of(line, text, marks.get(start..).unwrap_or_default()))
            .collect();
        Self { lines, width: u16::try_from(widest).unwrap_or(u16::MAX), markings }
    }
}

/// The mark of each character of `lines`, in turn. Cutting text into lines only collapses and drops spaces, so each
/// character takes the mark of the same character in `marked`; a space that replaces several takes the mark of the
/// first, as a browser does.
fn line_marks(lines: &[String], marked: &Marked) -> Vec<Mark> {
    let mut source = marked.text.chars().zip(&marked.marks);
    lines
        .iter()
        .flat_map(|line| line.chars())
        .map(|character| {
            source.find(|(from, _)| from.is_whitespace() == character.is_whitespace()).map(|(_, &mark)| mark).unwrap_or_default()
        })
        .collect()
}

/// The markings of `text`, the `line`th line, its characters taking `marks` in turn.
fn markings_of(line: usize, text: &str, marks: &[Mark]) -> Vec<Marking> {
    let mut markings: Vec<Marking> = Vec::new();
    for ((start, character), &mark) in text.char_indices().zip(marks) {
        let end = start + character.len_utf8();
        match markings.last_mut() {
            Some(last) if last.mark == mark => last.bytes.end = end,
            _ => markings.push(Marking { line, bytes: start..end, mark }),
        }
    }
    markings.retain(|marking| marking.mark != Mark::default());
    markings
}

/// The text inside the quotes then a Markdown string's backticks around it, each `<br>` a line end, its markup read.
fn unwrapped(text: &str, markup: Markup) -> Marked {
    let text = text.trim();
    let text = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text);
    let text = text.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')).unwrap_or(text);
    marked(&with_breaks_as_line_ends(text), markup)
}

/// `text` marked: an HTML label's icons drawn as symbols, then its markup left out.
fn marked(text: &str, markup: Markup) -> Marked {
    if markup.reads_tags() { markup.read(&icon::drawn(text)) } else { markup.read(text) }
}

/// The text's lines, spaces collapsed.
fn explicit_lines(text: &str) -> Vec<String> {
    let lines: Vec<String> = text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect();
    if lines.is_empty() { vec![String::new()] } else { lines }
}

/// Mermaid's `lineBreakRegex`, `<br\s*/?>` in any case, as a line end.
fn with_breaks_as_line_ends(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        out.push_str(&rest[..open]);
        let tag = &rest[open..];
        let length = tag.get(..3).filter(|name| name.eq_ignore_ascii_case("<br")).and_then(|_| {
            let after_space = tag[3..].trim_start_matches(char::is_whitespace);
            let after_slash = after_space.strip_prefix('/').unwrap_or(after_space);
            after_slash.starts_with('>').then(|| tag.len() - after_slash.len() + 1)
        });
        out.push_str(if length.is_some() { "\n" } else { "<" });
        rest = &tag[length.unwrap_or(1)..];
    }
    out.push_str(rest);
    out
}

/// The pieces on lines of at most `max_width` columns, a space between two on a line; a piece wider has its own.
fn filled(pieces: impl Iterator<Item = String>, max_width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    let mut last_width = 0;
    for piece in pieces {
        let width = text_width(&piece);
        match lines.last_mut() {
            Some(last) if last_width + 1 + width <= max_width => {
                last.push(' ');
                last.push_str(&piece);
                last_width += 1 + width;
            }
            _ => {
                lines.push(piece);
                last_width = width;
            }
        }
    }
    lines
}

/// The start of `text` that fits in `columns`.
fn within(text: &str, columns: usize) -> &str {
    let mut taken = 0;
    let end = text.char_indices().find(|&(start, character)| {
        taken += text_width(&text[start..start + character.len_utf8()]);
        taken > columns
    });
    &text[..end.map_or(text.len(), |(start, _)| start)]
}

/// `word` whole, or cut into pieces of at most `max_width` columns when it is longer than a line.
fn pieces(word: &str, max_width: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut rest = word;
    while let Some(end) = cut(rest, max_width) {
        let (piece, after) = rest.split_at(end);
        pieces.push(piece.to_owned());
        rest = after;
    }
    pieces.push(rest.to_owned());
    pieces
}

/// Where a word too long for a line is cut, `None` for a word that fits: after the last separator in the second half
/// of the line, so a path or a dotted name breaks between its parts, else at the last character that fits.
fn cut(word: &str, max_width: usize) -> Option<usize> {
    let mut columns = 0;
    let mut fitting: Vec<(usize, char, usize)> = Vec::new();
    for (start, character) in word.char_indices() {
        let end = start + character.len_utf8();
        columns += text_width(&word[start..end]);
        if columns > max_width {
            let &(last, ..) = fitting.last()?;
            let after_separator =
                fitting.iter().rev().find(|&&(_, character, columns)| SEPARATORS.contains(&character) && 2 * columns > max_width);
            return Some(after_separator.map_or(last, |&(end, ..)| end));
        }
        fitting.push((end, character, columns));
    }
    None
}

#[cfg(test)]
mod tests {
    use vt_canvas::{Emphasis, GlyphSet, Run};

    use crate::Role;
    use crate::graph::measure::rows;
    use crate::markup::letter;

    use super::*;

    #[test]
    fn a_wrapped_label_breaks_at_each_br_tag() {
        assert_eq!(Label::wrapped("one<br>two<br/>three<br />four", Markup::None).lines, ["one", "two", "three", "four"]);
    }

    #[test]
    fn a_break_tag_in_any_spelling_breaks_a_line_and_another_tag_stays() {
        assert_eq!(Label::wrapped("a<BR>b<br \t/>c<br/ >d<b>e", Markup::None).lines, ["a", "b", "c<br/ >d<b>e"]);
    }

    #[test]
    fn a_wrapped_label_wraps_at_spaces_past_the_limit() {
        let label = Label::wrapped("Investigate the effect of SOX2 on EMT in GBM", Markup::None);

        assert_eq!(label.lines, ["Investigate the effect of SOX2", "on EMT in GBM"]);
        assert_eq!(label.width, 30);
    }

    #[test]
    fn a_hanging_label_s_further_lines_stand_in_within_the_columns_and_one_line_keeps_them_all() {
        let hanging = |columns| {
            Label::hanging(|columns| Label::wrapped_as_written("one two six", Wrap::to(usize::from(columns), LongWords::Break)), columns, 2)
        };

        assert_eq!((hanging(11).lines, hanging(11).width), (vec!["one two six".to_owned()], 11));
        assert_eq!((hanging(9).lines, hanging(9).width), (vec!["one two".to_owned(), "  six".to_owned()], 7));
    }

    #[test]
    fn a_word_longer_than_the_limit_goes_on_as_many_lines_as_it_takes() {
        let label = Label::wrapped("see state-diagram-new-arrow-florbs-and-more now", Markup::None);

        assert_eq!(label.lines, ["see state-diagram-new-arrow-", "florbs-and-more now"]);
        assert_eq!(label.width, 28);
    }

    #[test]
    fn a_long_word_without_a_separator_in_the_second_half_of_the_line_is_cut_at_the_limit() {
        let word = format!("a.{}", "n".repeat(40));

        assert_eq!(Label::wrapped(&word, Markup::None).lines, [format!("a.{}", "n".repeat(28)), "n".repeat(12)]);
    }

    #[test]
    fn a_label_wraps_to_any_width_and_keeps_a_word_up_to_that_width_whole() {
        let label =
            Label::wrapped_as("one two three a-word-of-forty-columns-going-on-and-on", Markup::None, Wrap::to(40, LongWords::Break));

        assert_eq!(label.lines, ["one two three", "a-word-of-forty-columns-going-on-and-on"]);
        assert_eq!(Label::wrapped_as("one two three", Markup::None, Wrap::to(usize::MAX, LongWords::Break)).lines, ["one two three"]);
    }

    #[test]
    fn a_tight_wrap_breaks_or_cuts_a_word_wider_than_its_lines() {
        let tight = Wrap::to(6, LongWords::Break).tight();

        assert_eq!(Label::wrapped_as("Notification", Markup::None, tight).lines, ["Notifi", "cation"]);
        assert_eq!(Label::wrapped_as("Notification", Markup::None, Wrap { long_words: LongWords::Cut, ..tight }).width, 6);
    }

    #[test]
    fn a_long_word_cut_keeps_one_line_as_wide_as_the_limit() {
        let label = Label::wrapped_as("see state-diagram-new-arrow-florbs-and-more now", Markup::None, Wrap::wide(LongWords::Cut));

        assert_eq!(label.lines, ["see", "state-diagram-new-arrow-florbs-and-more", "now"]);
        assert_eq!(label.width, 30);
    }

    #[test]
    fn a_narrowed_label_wraps_sooner_and_keeps_a_word_no_longer_than_a_wide_line_whole() {
        let narrowed = Wrap::wide(LongWords::Break).narrowed(14);

        let label = Label::wrapped_as("Sleep and chill at home SAM.CommonFA.FMESummary", Markup::None, narrowed);

        assert_eq!(label.lines, ["Sleep and", "chill at home", "SAM.CommonFA.FMESummary"]);
        assert_eq!(label.width, 23);
    }

    #[test]
    fn a_label_on_one_line_is_cut_again_with_its_emphasis() {
        let label = Label::single_line("`Retry **after a** backoff`", Markup::TagsAndMarkdown);

        let rewrapped = label.rewrapped(Wrap::to(11, LongWords::Break));

        assert_eq!(rewrapped.lines, ["Retry after", "a backoff"]);
        assert_eq!(rewrapped.markings, [Marking { line: 0, bytes: 6..11, mark: BOLD }, Marking { line: 1, bytes: 0..1, mark: BOLD }]);
    }

    #[test]
    fn a_word_of_any_length_is_cut_in_one_pass_over_it() {
        let word = "n".repeat(60_000);

        assert_eq!(Label::wrapped_as(&word, Markup::None, Wrap::to(usize::MAX, LongWords::Break)).lines, std::slice::from_ref(&word));
        assert_eq!(Label::wrapped_as(&word, Markup::None, Wrap::to(6, LongWords::Break).tight()).lines.len(), 10_000);
    }

    #[test]
    fn a_word_as_long_as_the_limit_keeps_its_line() {
        assert_eq!(Label::wrapped(&"n".repeat(30), Markup::None).lines, ["n".repeat(30)]);
    }

    #[test]
    fn a_long_word_of_wide_characters_is_cut_by_columns() {
        assert_eq!(Label::wrapped(&"漢".repeat(16), Markup::None).lines, ["漢".repeat(15), "漢".to_owned()]);
    }

    #[test]
    fn an_empty_wrapped_label_has_one_empty_line() {
        assert_eq!(Label::wrapped("", Markup::None).lines, [""]);
    }

    #[test]
    fn quotes_around_a_label_are_left_out() {
        assert_eq!(Label::single_line("\"PR → develop\"", Markup::None).lines, ["PR → develop"]);
    }

    #[test]
    fn a_label_broken_as_written_keeps_the_quotes_around_it() {
        assert_eq!(Label::broken_as_written("\"a b\"", Markup::None, Wrap::to(2, LongWords::Break)).lines, ["\"a", "b\""]);
    }

    #[test]
    fn the_backticks_around_a_markdown_string_are_left_out() {
        assert_eq!(Label::wrapped("\"`The dog in **the** hog`\"", Markup::None).lines, ["The dog in **the** hog"]);
        assert_eq!(Label::single_line("`The dog`", Markup::None).lines, ["The dog"]);
    }

    const BOLD: Mark = Mark { emphasis: Emphasis::BOLD, role: None };

    #[test]
    fn a_label_wrapped_as_written_keeps_its_quotes_markup_and_break_tags_and_collapses_its_spaces() {
        let wrap = Wrap::to(8, LongWords::Break).tight();

        assert_eq!(Label::wrapped_as_written("\"`a`  **b**<br/>c\"", wrap).lines, ["\"`a`", "**b**<br", "/>c\""]);
        assert_eq!(Label::broken_as_written(" `a`  b<br/>c", Markup::None, wrap).lines, ["`a` b", "c"]);
    }

    #[test]
    fn a_whole_line_is_as_wide_as_its_text() {
        assert_eq!(Label::whole_line(&"n".repeat(70)).width, 70);
    }

    #[test]
    fn a_label_in_bold_marks_each_line_whole() {
        let label = Label::wrapped("one<br>two", Markup::None).bold();

        assert_eq!(label.markings, [Marking { line: 0, bytes: 0..3, mark: BOLD }, Marking { line: 1, bytes: 0..3, mark: BOLD }]);
    }
    const ITALIC: Mark = Mark { emphasis: Emphasis::ITALIC, role: None };

    fn code() -> Mark {
        Mark { role: Some(Role::Code), ..Mark::default() }
    }

    /// Each character of `label` but its spaces, with the mark it is drawn with.
    fn drawn_marks(label: &Label) -> Vec<(char, Mark)> {
        let mut marks = Vec::new();
        for line in label.styled_lines() {
            let mark = |at: usize| {
                line.markings.iter().find(|marking| marking.bytes.contains(&at)).map_or(Mark::default(), |marking| marking.mark)
            };
            marks.extend(line.text.char_indices().filter(|(_, char)| !char.is_whitespace()).map(|(at, char)| (char, mark(at))));
        }
        marks
    }

    #[test]
    fn every_character_but_spaces_keeps_its_mark_however_the_label_is_cut_into_lines() {
        let texts = [
            "a\tb **c\u{a0}d**  e",
            "<b>漢字かな</b> 漢字 <i>かなカナ</i>",
            "**a-very-long-word-cut-over-several-lines** and *another_long_word_without_a_break*",
            "<i>one<br>two</i> three<br/><b>four five</b>",
            "<code>long code span</code> **bold <code>in code</code>** tail",
        ];
        let wraps = [Wrap::wide(LongWords::Break), Wrap::to(6, LongWords::Break).tight(), Wrap::to(6, LongWords::Cut).tight()];

        for (text, wrap) in texts.iter().flat_map(|text| wraps.map(|wrap| (text, wrap))) {
            let source = unwrapped(text, Markup::TagsAndMarkdown);
            let written: Vec<(char, Mark)> = source.text.chars().zip(source.marks).filter(|(char, _)| !char.is_whitespace()).collect();

            assert_eq!(drawn_marks(&Label::wrapped_as(text, Markup::TagsAndMarkdown, wrap)), written, "{text:?} wrapped as {wrap:?}");
        }
    }

    #[test]
    fn markup_is_left_out_and_its_emphasis_kept_on_the_lines_it_wraps_onto() {
        let label = Label::wrapped_as("\"`plain **bold words** <i>it</i>`\"", Markup::TagsAndMarkdown, Wrap::to(10, LongWords::Break));

        let markings = vec![
            Marking { line: 0, bytes: 6..10, mark: BOLD },
            Marking { line: 1, bytes: 0..5, mark: BOLD },
            Marking { line: 1, bytes: 6..8, mark: ITALIC },
        ];
        assert_eq!(label, Label { lines: vec!["plain bold".to_owned(), "words it".to_owned()], width: 10, markings });
    }

    #[test]
    fn a_bold_tag_goes_on_across_a_line_break() {
        let markings = vec![Marking { line: 0, bytes: 0..3, mark: BOLD }, Marking { line: 1, bytes: 0..3, mark: BOLD }];

        assert_eq!(
            Label::wrapped("<b>one<br>two</b>", Markup::Tags),
            Label { lines: vec!["one".to_owned(), "two".to_owned()], width: 3, markings }
        );
        assert_eq!(Label::single_line("<b>one<br>two</b>", Markup::Tags).markings, [Marking { line: 0, bytes: 0..7, mark: BOLD }]);
    }

    #[test]
    fn a_label_without_markup_shows_tags_and_markdown_as_written() {
        assert_eq!(
            Label::wrapped("<b>a</b> **b**", Markup::None),
            Label { lines: vec!["<b>a</b> **b**".to_owned()], width: 14, markings: Vec::new() }
        );
    }

    #[test]
    fn a_single_line_label_joins_its_lines_with_spaces() {
        assert_eq!(Label::single_line("Push to develop<br/>(e.g. a PR merge)", Markup::None).lines, ["Push to develop (e.g. a PR merge)"]);
    }

    #[test]
    fn a_label_as_written_keeps_its_spaces_and_quotes_and_leaves_its_markup_out() {
        let label = Label::as_written(" \"**a**  b\"", Markup::Markdown);

        let markings = vec![Marking { line: 0, bytes: 2..3, mark: BOLD }];
        assert_eq!(label, Label { lines: vec![" \"a  b\"".to_owned()], width: 7, markings });
    }

    #[test]
    fn stacked_labels_keep_the_emphasis_of_each_on_its_own_lines() {
        let stacked = Label::stacked([Label::wrapped("a<br>b", Markup::None), Label::wrapped("*long*", Markup::Markdown)]);

        let markings = vec![Marking { line: 2, bytes: 0..4, mark: ITALIC }];
        assert_eq!(stacked, Label { lines: vec!["a".to_owned(), "b".to_owned(), "long".to_owned()], width: 4, markings });
    }

    #[test]
    fn labels_beside_each_other_are_padded_to_their_columns_their_emphasis_moved_along() {
        let columns = [Label::as_written("*ab*", Markup::Markdown), Label::wrapped("c<br>**d**", Markup::Markdown)];

        let beside = Label::beside(&columns, &[4, 1], "  ");

        let markings = vec![Marking { line: 0, bytes: 0..2, mark: ITALIC }, Marking { line: 1, bytes: 6..7, mark: BOLD }];
        assert_eq!(beside, Label { lines: vec!["ab    c".to_owned(), "      d".to_owned()], width: 7, markings });
    }

    #[test]
    fn labels_beside_each_other_cut_their_markings_to_the_spaces_left_out_at_the_end() {
        let columns = [Label::as_written("<code>a </code>", Markup::Tags), Label::as_written("<code> </code>", Markup::Tags)];

        let beside = Label::beside(&columns, &[2, 1], "");

        let markings = vec![Marking { line: 0, bytes: 0..1, mark: code() }];
        assert_eq!(beside, Label { lines: vec!["a".to_owned()], width: 1, markings });
    }

    #[test]
    fn a_padded_label_moves_its_emphasis_past_the_space_before() {
        let padded = Label::single_line("<b>t</b>", Markup::Tags).padded();

        let markings = vec![Marking { line: 0, bytes: 1..2, mark: BOLD }];
        assert_eq!(padded, Label { lines: vec![" t ".to_owned()], width: 3, markings });
    }

    #[test]
    fn code_goes_on_across_a_line_break_and_a_wrap_without_its_spaces_between_lines() {
        let label = Label::wrapped_as("a <code>one<br>two three</code> b", Markup::Tags, Wrap::to(9, LongWords::Break));

        let markings = vec![Marking { line: 0, bytes: 2..5, mark: code() }, Marking { line: 1, bytes: 0..9, mark: code() }];
        let lines = vec!["a one".to_owned(), "two three".to_owned(), "b".to_owned()];
        assert_eq!(label, Label { lines, width: 9, markings });
    }

    #[test]
    fn code_inside_bold_is_one_marking_apart_from_the_bold_text_around_it() {
        let label = Label::single_line("<b>a <code>x</code></b>", Markup::Tags);

        let markings = vec![
            Marking { line: 0, bytes: 0..2, mark: BOLD },
            Marking { line: 0, bytes: 2..3, mark: Mark { role: Some(Role::Code), ..BOLD } },
        ];
        assert_eq!(label.markings, markings);
    }

    #[test]
    fn a_space_between_two_code_tags_stays_out_of_their_markings() {
        let markings = vec![Marking { line: 0, bytes: 0..1, mark: code() }, Marking { line: 0, bytes: 2..3, mark: code() }];

        assert_eq!(Label::single_line("<code>a</code> <code>b</code> x", Markup::Tags).markings, markings);
        assert_eq!(Label::wrapped("<code>a</code>   <code>b</code> x", Markup::Tags).markings, markings);
    }

    #[test]
    fn spaces_collapsed_into_one_take_the_mark_of_the_first() {
        assert_eq!(Label::wrapped("<code>a </code> b", Markup::Tags).markings, [Marking { line: 0, bytes: 0..2, mark: code() }]);
        assert_eq!(
            Label::wrapped("<code>a</code> <code> b</code>", Markup::Tags).markings,
            [Marking { line: 0, bytes: 0..1, mark: code() }, Marking { line: 0, bytes: 2..3, mark: code() }]
        );
    }

    #[test]
    fn a_label_as_written_keeps_the_mark_of_each_of_its_spaces() {
        let label = Label::as_written("<code>a </code> b", Markup::Tags);

        assert_eq!(label.markings, [Marking { line: 0, bytes: 0..2, mark: code() }]);
    }

    #[test]
    fn a_padded_label_keeps_its_code_as_wide_as_written_past_the_space_before() {
        let padded = Label::single_line("<code>ab</code>", Markup::Tags).padded();

        let markings = vec![Marking { line: 0, bytes: 1..3, mark: code() }];
        assert_eq!(padded, Label { lines: vec![" ab ".to_owned()], width: 4, markings });
    }

    #[test]
    fn an_html_label_draws_its_icons_inside_its_markup() {
        let markings = vec![Marking { line: 0, bytes: 0..3, mark: BOLD }];

        assert_eq!(
            Label::wrapped("<b>fa:fa-check</b> fab:fa-github Repo", Markup::Tags),
            Label { lines: vec!["✓ Repo".to_owned()], width: 6, markings }
        );
    }

    #[test]
    fn an_icon_counts_the_columns_of_its_symbol() {
        assert_eq!(Label::single_line("fa:fa-car fa:fa-user", Markup::Tags).width, 4);
    }

    #[test]
    fn an_edge_label_drawing_nothing_is_none() {
        assert_eq!(Label::on_edge("", Markup::Tags), None);
        assert_eq!(Label::on_edge("fab:fa-github", Markup::Tags), None);
        assert_eq!(Label::on_edge("fab:fa-github", Markup::None).map(|label| label.lines), Some(vec!["fab:fa-github".to_owned()]));
    }

    #[test]
    fn a_label_reading_no_tags_shows_its_icons_as_written() {
        assert_eq!(Label::wrapped("fa:fa-check", Markup::None).lines, ["fa:fa-check"]);
        assert_eq!(Label::as_written("fa:fa-check", Markup::Markdown).lines, ["fa:fa-check"]);
    }

    /// Each row's cells spelt as [`letter`] does.
    fn emphasis_drawn(canvas: &Canvas<Paint>) -> Vec<String> {
        let row = |runs: Vec<Run<Paint>>| runs.iter().flat_map(|run| run.text.chars().map(|_| letter(run.emphasis))).collect();
        canvas.rows(GlyphSet::Unicode).map(row).collect()
    }

    /// Each row's cells spelt `c` in the code role, `.` in any other.
    fn code_drawn(canvas: &Canvas<Paint>) -> Vec<String> {
        let spelt = |run: &Run<Paint>| if run.role.role == Role::Code { 'c' } else { '.' };
        let row = |runs: Vec<Run<Paint>>| runs.iter().flat_map(|run| run.text.chars().map(|_| spelt(run))).collect();
        canvas.rows(GlyphSet::Unicode).map(row).collect()
    }

    #[test]
    fn a_line_is_written_with_its_emphasis_on_its_cells() {
        let label = Label::wrapped("<b>one</b> two<br><i>th<b>ree</b></i>", Markup::Tags);
        let mut canvas = Canvas::new(9, 2).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(1, 0), 9, Role::Label.into());
        label.styled_lines().nth(1).unwrap().write(&mut canvas, Point::new(1, 1), 9, Role::Label.into());

        assert_eq!(rows(&canvas), [" one two ", " three   "]);
        assert_eq!(emphasis_drawn(&canvas), [".bbb.....", ".iiBBB..."]);
    }

    #[test]
    fn a_line_cut_keeps_its_emphasis_up_to_a_plain_ellipsis() {
        let label = Label::single_line("**bold words**", Markup::Markdown);
        let mut canvas = Canvas::new(6, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(0, 0), 6, Role::Label.into());

        assert_eq!(rows(&canvas), ["bold ⋯"]);
        assert_eq!(emphasis_drawn(&canvas), ["bbbbb."]);
    }

    #[test]
    fn a_line_cut_by_the_edge_of_the_canvas_keeps_its_emphasis_up_to_the_ellipsis() {
        let label = Label::single_line("<i>italic</i>", Markup::Tags);
        let mut canvas = Canvas::new(5, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(1, 0), 10, Role::Label.into());

        assert_eq!(rows(&canvas), [" ita⋯"]);
        assert_eq!(emphasis_drawn(&canvas), [".iii."]);
    }

    fn numbered(items: &[&str]) -> Vec<Item> {
        items.iter().enumerate().map(|(index, &text)| Item { text: text.to_owned(), role: Role::series(index, 12) }).collect()
    }

    fn list(items: &[&str], wrap: Wrap) -> Vec<String> {
        Label::listed(&numbered(items), wrap).lines
    }

    #[test]
    fn each_item_of_a_list_is_drawn_for_its_role_on_every_line_and_the_commas_for_the_label_s() {
        let label = Label::listed(&numbered(&["Me", "a long name", "Cat"]), Wrap::to(6, LongWords::Break).tight());
        let mut canvas = Canvas::new(6, label.height()).unwrap();
        for (y, line) in (0..).zip(label.styled_lines()) {
            line.write(&mut canvas, Point::new(0, y), label.width, Role::Label.into());
        }

        let drawn: Vec<(String, Role)> = canvas.rows(GlyphSet::Unicode).flatten().map(|run| (run.text, run.role.role)).collect();
        let of = |role: Role| drawn.iter().filter(|(_, drawn)| *drawn == role).map(|(text, _)| text.as_str()).collect::<Vec<_>>();
        assert_eq!([of(Role::Series(0)), of(Role::Series(1)), of(Role::Series(2))], [vec!["Me"], vec!["a", "long", "name"], vec!["Cat"]]);
        assert_eq!(of(Role::Label), [", ", ","]);
    }

    #[test]
    fn a_list_breaks_between_its_items_and_inside_one_wider_than_a_line() {
        let wrap = Wrap::to(12, LongWords::Break);

        assert_eq!(list(&["Me", "Data team", "Cat"], wrap), ["Me,", "Data team,", "Cat"]);
        assert_eq!(list(&["Me", "Customer success team"], wrap), ["Me, Customer", "success team"]);
    }

    #[test]
    fn a_list_draws_an_items_line_break_as_a_space_and_nothing_without_items() {
        assert_eq!(list(&["a<br/>b", "c"], Wrap::to(12, LongWords::Break)), ["a b, c"]);
        assert_eq!(list(&[], Wrap::to(12, LongWords::Break)), [""; 0]);
    }

    #[test]
    fn a_line_writes_its_code_in_the_code_role_and_keeps_its_emphasis() {
        let label = Label::single_line("a <b><code>bc</code></b> d", Markup::Tags);
        let mut canvas = Canvas::new(6, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(0, 0), 6, Role::Label.into());

        assert_eq!(rows(&canvas), ["a bc d"]);
        assert_eq!(code_drawn(&canvas), ["..cc.."]);
        assert_eq!(emphasis_drawn(&canvas), ["..bb.."]);
    }

    #[test]
    fn a_line_cut_keeps_its_code_up_to_an_ellipsis_in_the_label_role() {
        let label = Label::single_line("<code>long code</code>", Markup::Tags);
        let mut canvas = Canvas::new(6, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(0, 0), 6, Role::Label.into());

        assert_eq!(rows(&canvas), ["long ⋯"]);
        assert_eq!(code_drawn(&canvas), ["ccccc."]);
    }

    #[test]
    fn code_text_is_written_in_the_code_role_with_its_colours_and_emphasis() {
        let paint = Paint { role: Role::Label, colour: Some(crate::paint::Rgb::new(1, 2, 3)), fill: None };
        let mark = Mark { role: Some(Role::Code), ..BOLD };

        assert_eq!(style(mark, paint), vt_canvas::Style { role: Paint { role: Role::Code, ..paint }, emphasis: Emphasis::BOLD });
        assert_eq!(style(Mark::default(), paint), vt_canvas::Style::from(paint));
    }
}
