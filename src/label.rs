//! Text cut into the lines it is drawn on: where the source breaks it, then wrapped at spaces.

use std::ops::Range;

use vt_canvas::{Canvas, Emphasis, Point, Style, text_width};

use crate::Paint;
use crate::markup::{Marked, Markup};
use crate::settings::LongWords;

/// Widest line of a wrapped label: longer text wraps at spaces, a longer word goes on as many lines as it takes.
const MAX_WRAPPED_COLUMNS: usize = 30;
/// Widest one-line label: an edge's or a group's.
const MAX_LINE_COLUMNS: usize = 60;
/// Characters a long word is best cut after.
const SEPARATORS: [char; 8] = ['.', '/', '-', '_', ':', ',', '=', '&'];

/// Text drawn in a node or on an edge, already cut into the lines it is drawn on, its markup left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Label {
    pub(crate) lines: Vec<String>,
    /// Columns of the widest line, at most the label kind's limit.
    pub(crate) width: u16,
    /// The parts of its lines its markup emphasizes, in order, for drawing them bold or italic; the rest is plain.
    pub(crate) emphasized: Vec<Emphasized>,
}

/// Bytes of one of a label's lines drawn with the same emphasis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Emphasized {
    pub(crate) line: usize,
    pub(crate) bytes: Range<usize>,
    pub(crate) emphasis: Emphasis,
}

impl Emphasized {
    fn moved(&self, bytes: usize) -> Self {
        Self { bytes: self.bytes.start + bytes..self.bytes.end + bytes, ..self.clone() }
    }
}

/// One of a label's lines and its emphasized parts, in order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Line<'a> {
    pub(crate) text: &'a str,
    parts: &'a [Emphasized],
}

impl Line<'_> {
    /// Writes the line from `at` as [`Canvas::text_cut`] does, then its emphasized parts over it, bold or italic, up
    /// to the ellipsis when the line is cut.
    pub(crate) fn write(self, canvas: &mut Canvas<Paint>, at: Point, max_width: u16, paint: Paint) {
        canvas.text_cut(at, self.text, max_width, paint);
        let room = usize::from(max_width.min(canvas.width().saturating_sub(at.x)));
        let shown = if text_width(self.text) <= room { room } else { room.saturating_sub(1) };
        let (mut column, mut byte) = (0, 0);
        for part in self.parts {
            column += text_width(&self.text[byte..part.bytes.start]);
            byte = part.bytes.start;
            let Some(left) = shown.checked_sub(column).filter(|&left| left > 0) else { break };
            let x = at.x.saturating_add(u16::try_from(column).unwrap_or(u16::MAX));
            canvas.text(Point::new(x, at.y), within(&self.text[part.bytes.clone()], left), Style { role: paint, emphasis: part.emphasis });
        }
    }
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
        let word = wrap.word.max(1);
        let whole = |piece: &str| vec![piece.to_owned()];
        let broken = |piece: &str| if wrap.long_words == LongWords::Break { pieces(piece, word) } else { whole(piece) };
        let marked = unwrapped(text, markup);
        let lines: Vec<String> =
            explicit_lines(&marked.text).iter().flat_map(|line| filled(line.split(' ').flat_map(broken), wrap.columns)).collect();
        Self::new(lines, word.max(wrap.columns), &marked)
    }

    /// One line: the source's line breaks become spaces.
    pub(crate) fn single_line(text: &str, markup: Markup) -> Self {
        let marked = unwrapped(text, markup);
        Self::new(vec![explicit_lines(&marked.text).join(" ")], MAX_LINE_COLUMNS, &marked)
    }

    /// One line as written, only its markup left out.
    pub(crate) fn as_written(text: &str, markup: Markup) -> Self {
        let marked = markup.read(text);
        Self::new(vec![marked.text.clone()], MAX_LINE_COLUMNS, &marked)
    }

    /// The lines of `labels`, one label under the other.
    pub(crate) fn stacked(labels: impl IntoIterator<Item = Self>) -> Self {
        let mut stack = Self::default();
        for label in labels {
            let below = stack.lines.len();
            stack.width = stack.width.max(label.width);
            stack.emphasized.extend(label.emphasized.into_iter().map(|part| Emphasized { line: below + part.line, ..part }));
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
        let mut emphasized = Vec::new();
        for line in 0..height {
            let mut text = String::new();
            for (index, (column, &width)) in cells.iter().zip(widths).enumerate() {
                if index > 0 {
                    text.push_str(gap);
                }
                let cell = column.get(line).copied().unwrap_or_default();
                emphasized.extend(cell.parts.iter().map(|part| Emphasized { line, ..part.moved(text.len()) }));
                text.push_str(cell.text);
                text.push_str(&" ".repeat(width.saturating_sub(text_width(cell.text))));
            }
            lines.push(text.trim_end().to_owned());
        }
        let widest = lines.iter().map(|line| text_width(line)).max().unwrap_or(0);
        Self { lines, width: u16::try_from(widest).unwrap_or(u16::MAX), emphasized }
    }

    /// The same with a space before and after each line.
    pub(crate) fn padded(&self) -> Self {
        Self {
            lines: self.lines.iter().map(|line| format!(" {line} ")).collect(),
            width: self.width.saturating_add(2),
            emphasized: self.emphasized.iter().map(|part| part.moved(1)).collect(),
        }
    }

    /// Each line with its emphasized parts, to write it.
    pub(crate) fn styled_lines(&self) -> impl Iterator<Item = Line<'_>> {
        self.lines.iter().enumerate().map(|(index, text)| {
            let start = self.emphasized.partition_point(|part| part.line < index);
            let end = self.emphasized.partition_point(|part| part.line <= index);
            Line { text, parts: &self.emphasized[start..end] }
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

    /// Cutting text into lines only drops spaces, so the characters of `lines` take the emphasis of the characters of
    /// `marked` but its spaces, in turn.
    fn new(lines: Vec<String>, max_width: usize, marked: &Marked) -> Self {
        let widest = lines.iter().map(|line| text_width(line)).max().unwrap_or(0).min(max_width);
        let shown: Vec<Emphasis> = marked
            .text
            .chars()
            .zip(&marked.emphasis)
            .filter(|(character, _)| !character.is_whitespace())
            .map(|(_, &emphasis)| emphasis)
            .collect();
        let starts = lines.iter().scan(0, |taken, line| {
            let start = *taken;
            *taken += line.chars().filter(|character| !character.is_whitespace()).count();
            Some(start)
        });
        let emphasized = lines
            .iter()
            .zip(starts)
            .enumerate()
            .flat_map(|(line, (text, start))| emphasized(line, text, shown.get(start..).unwrap_or_default()))
            .collect();
        Self { lines, width: u16::try_from(widest).unwrap_or(u16::MAX), emphasized }
    }
}

/// The emphasized parts of `text`, the `line`th line, its characters but spaces taking `emphasis` in turn; a space
/// between two characters of one emphasis is in their part.
fn emphasized(line: usize, text: &str, emphasis: &[Emphasis]) -> Vec<Emphasized> {
    let mut parts: Vec<Emphasized> = Vec::new();
    let shown = text.char_indices().filter(|(_, character)| !character.is_whitespace());
    for ((start, character), &emphasis) in shown.zip(emphasis) {
        let end = start + character.len_utf8();
        match parts.last_mut() {
            Some(last) if last.emphasis == emphasis => last.bytes.end = end,
            _ => parts.push(Emphasized { line, bytes: start..end, emphasis }),
        }
    }
    parts.retain(|part| part.emphasis != Emphasis::default());
    parts
}

/// The text inside the quotes then a Markdown string's backticks around it, each `<br>` a line end, its markup read.
fn unwrapped(text: &str, markup: Markup) -> Marked {
    let text = text.trim();
    let text = text.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')).unwrap_or(text);
    let text = text.strip_prefix('`').and_then(|rest| rest.strip_suffix('`')).unwrap_or(text);
    markup.read(&with_breaks_as_line_ends(text))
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
    for piece in pieces {
        match lines.last_mut() {
            Some(last) if text_width(last) + 1 + text_width(&piece) <= max_width => {
                last.push(' ');
                last.push_str(&piece);
            }
            _ => lines.push(piece),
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
    use vt_canvas::{GlyphSet, Run};

    use crate::Role;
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
    fn the_backticks_around_a_markdown_string_are_left_out() {
        assert_eq!(Label::wrapped("\"`The dog in **the** hog`\"", Markup::None).lines, ["The dog in **the** hog"]);
        assert_eq!(Label::single_line("`The dog`", Markup::None).lines, ["The dog"]);
    }

    const BOLD: Emphasis = Emphasis::BOLD;
    const ITALIC: Emphasis = Emphasis::ITALIC;

    #[test]
    fn markup_is_left_out_and_its_emphasis_kept_on_the_lines_it_wraps_onto() {
        let label = Label::wrapped_as("\"`plain **bold words** <i>it</i>`\"", Markup::TagsAndMarkdown, Wrap::to(10, LongWords::Break));

        let emphasized = vec![
            Emphasized { line: 0, bytes: 6..10, emphasis: BOLD },
            Emphasized { line: 1, bytes: 0..5, emphasis: BOLD },
            Emphasized { line: 1, bytes: 6..8, emphasis: ITALIC },
        ];
        assert_eq!(label, Label { lines: vec!["plain bold".to_owned(), "words it".to_owned()], width: 10, emphasized });
    }

    #[test]
    fn a_bold_tag_goes_on_across_a_line_break() {
        let emphasized = vec![Emphasized { line: 0, bytes: 0..3, emphasis: BOLD }, Emphasized { line: 1, bytes: 0..3, emphasis: BOLD }];

        assert_eq!(
            Label::wrapped("<b>one<br>two</b>", Markup::Tags),
            Label { lines: vec!["one".to_owned(), "two".to_owned()], width: 3, emphasized }
        );
        assert_eq!(Label::single_line("<b>one<br>two</b>", Markup::Tags).emphasized, [Emphasized { line: 0, bytes: 0..7, emphasis: BOLD }]);
    }

    #[test]
    fn a_label_without_markup_shows_tags_and_markdown_as_written() {
        assert_eq!(
            Label::wrapped("<b>a</b> **b**", Markup::None),
            Label { lines: vec!["<b>a</b> **b**".to_owned()], width: 14, emphasized: Vec::new() }
        );
    }

    #[test]
    fn a_single_line_label_joins_its_lines_with_spaces() {
        assert_eq!(Label::single_line("Push to develop<br/>(e.g. a PR merge)", Markup::None).lines, ["Push to develop (e.g. a PR merge)"]);
    }

    #[test]
    fn a_label_as_written_keeps_its_spaces_and_quotes_and_leaves_its_markup_out() {
        let label = Label::as_written(" \"**a**  b\"", Markup::Markdown);

        let emphasized = vec![Emphasized { line: 0, bytes: 2..3, emphasis: BOLD }];
        assert_eq!(label, Label { lines: vec![" \"a  b\"".to_owned()], width: 7, emphasized });
    }

    #[test]
    fn stacked_labels_keep_the_emphasis_of_each_on_its_own_lines() {
        let stacked = Label::stacked([Label::wrapped("a<br>b", Markup::None), Label::wrapped("*long*", Markup::Markdown)]);

        let emphasized = vec![Emphasized { line: 2, bytes: 0..4, emphasis: ITALIC }];
        assert_eq!(stacked, Label { lines: vec!["a".to_owned(), "b".to_owned(), "long".to_owned()], width: 4, emphasized });
    }

    #[test]
    fn labels_beside_each_other_are_padded_to_their_columns_their_emphasis_moved_along() {
        let columns = [Label::as_written("*ab*", Markup::Markdown), Label::wrapped("c<br>**d**", Markup::Markdown)];

        let beside = Label::beside(&columns, &[4, 1], "  ");

        let emphasized = vec![Emphasized { line: 0, bytes: 0..2, emphasis: ITALIC }, Emphasized { line: 1, bytes: 6..7, emphasis: BOLD }];
        assert_eq!(beside, Label { lines: vec!["ab    c".to_owned(), "      d".to_owned()], width: 7, emphasized });
    }

    #[test]
    fn a_padded_label_moves_its_emphasis_past_the_space_before() {
        let padded = Label::single_line("<b>t</b>", Markup::Tags).padded();

        let emphasized = vec![Emphasized { line: 0, bytes: 1..2, emphasis: BOLD }];
        assert_eq!(padded, Label { lines: vec![" t ".to_owned()], width: 3, emphasized });
    }

    /// Each row's cells spelt as [`letter`] does.
    fn emphasis_drawn(canvas: &Canvas<Paint>) -> Vec<String> {
        let row = |runs: Vec<Run<Paint>>| runs.iter().flat_map(|run| run.text.chars().map(|_| letter(run.emphasis))).collect();
        canvas.rows(GlyphSet::Unicode).map(row).collect()
    }

    fn drawn(canvas: &Canvas<Paint>) -> Vec<String> {
        canvas.lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn a_line_is_written_with_its_emphasis_on_its_cells() {
        let label = Label::wrapped("<b>one</b> two<br><i>th<b>ree</b></i>", Markup::Tags);
        let mut canvas = Canvas::new(9, 2).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(1, 0), 9, Role::Label.into());
        label.styled_lines().nth(1).unwrap().write(&mut canvas, Point::new(1, 1), 9, Role::Label.into());

        assert_eq!(drawn(&canvas), [" one two ", " three   "]);
        assert_eq!(emphasis_drawn(&canvas), [".bbb.....", ".iiBBB..."]);
    }

    #[test]
    fn a_line_cut_keeps_its_emphasis_up_to_a_plain_ellipsis() {
        let label = Label::single_line("**bold words**", Markup::Markdown);
        let mut canvas = Canvas::new(6, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(0, 0), 6, Role::Label.into());

        assert_eq!(drawn(&canvas), ["bold ⋯"]);
        assert_eq!(emphasis_drawn(&canvas), ["bbbbb."]);
    }

    #[test]
    fn a_line_cut_by_the_edge_of_the_canvas_keeps_its_emphasis_up_to_the_ellipsis() {
        let label = Label::single_line("<i>italic</i>", Markup::Tags);
        let mut canvas = Canvas::new(5, 1).unwrap();

        label.first_line().unwrap().write(&mut canvas, Point::new(1, 0), 10, Role::Label.into());

        assert_eq!(drawn(&canvas), [" ita⋯"]);
        assert_eq!(emphasis_drawn(&canvas), [".iii."]);
    }
}
