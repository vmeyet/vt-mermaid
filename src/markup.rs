//! Emphasis written in a label, as HTML tags or Markdown: left out of the text, kept as each character's mark.
//! A `<code>` tag is left out too, its text marked as code.

use vt_canvas::Emphasis;

use crate::{Paint, Role};

/// The emphasis a label's renderer in mermaid shows as bold or italic; what it does not read shows as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Markup {
    /// Nothing: the label shows as written.
    None,
    /// `<b>` and `<strong>` bold, `<i>` and `<em>` italic, `<code>` code, in any case, as an HTML label shows them.
    Tags,
    /// `**bold**` and `__bold__`, `*italic*` and `_italic_`, as mermaid's Markdown (marked) reads them.
    Markdown,
    TagsAndMarkdown,
}

/// Text with its markup left out, and the mark of each of its characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Marked {
    pub(crate) text: String,
    /// One for each character of `text`, in order.
    pub(crate) marks: Vec<Mark>,
}

/// What a label's markup sets on one of its characters: bold or italic, and whether it is inside `<code>`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Mark {
    pub(crate) emphasis: Emphasis,
    pub(crate) code: bool,
}

impl Mark {
    /// How text with this mark is written in `paint`: code takes [`Role::Code`] and keeps the colours.
    pub(crate) fn written(self, paint: Paint) -> vt_canvas::Style<Paint> {
        let role = if self.code { Role::Code } else { paint.role };
        vt_canvas::Style { role: Paint { role, ..paint }, emphasis: self.emphasis }
    }
}

impl Markup {
    /// `text` without the markup this renderer reads; an unknown tag and a delimiter left unmatched stay as written.
    /// A tag left open goes on to the end, and a closing tag with none open is left out, as a browser does.
    /// One pass over the text, whatever it holds.
    pub(crate) fn read(self, text: &str) -> Marked {
        let characters: Vec<char> = text.chars().collect();
        let (tokens, runs) = tokens(&characters, self);
        marked(&tokens, &matched(runs))
    }

    fn reads_tags(self) -> bool {
        matches!(self, Self::Tags | Self::TagsAndMarkdown)
    }

    fn reads_markdown(self) -> bool {
        matches!(self, Self::Markdown | Self::TagsAndMarkdown)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Bold,
    Italic,
    Code,
}

impl Style {
    const ALL: [Self; 3] = [Self::Bold, Self::Italic, Self::Code];

    fn emphasis(self) -> Emphasis {
        match self {
            Self::Bold => Emphasis::BOLD,
            Self::Italic => Emphasis::ITALIC,
            Self::Code => Emphasis::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Token {
    Character(char),
    Open(Style),
    Close(Style),
    /// The run of Markdown delimiters at this index of the runs.
    Run(usize),
}

/// A run of `*` or of `_`, and what matching made of it.
#[derive(Debug, Clone)]
struct Run {
    delimiter: char,
    /// Its delimiters no other run has matched yet.
    left: usize,
    can_open: bool,
    can_close: bool,
    opens: Vec<Style>,
    closes: Vec<Style>,
}

const TAGS: [(&str, Token); 10] = [
    ("<b>", Token::Open(Style::Bold)),
    ("</b>", Token::Close(Style::Bold)),
    ("<strong>", Token::Open(Style::Bold)),
    ("</strong>", Token::Close(Style::Bold)),
    ("<i>", Token::Open(Style::Italic)),
    ("</i>", Token::Close(Style::Italic)),
    ("<em>", Token::Open(Style::Italic)),
    ("</em>", Token::Close(Style::Italic)),
    ("<code>", Token::Open(Style::Code)),
    ("</code>", Token::Close(Style::Code)),
];

/// The text as characters, the tags `markup` reads and its runs of Markdown delimiters, those apart.
fn tokens(characters: &[char], markup: Markup) -> (Vec<Token>, Vec<Run>) {
    let mut tokens = Vec::with_capacity(characters.len());
    let mut runs = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        let tag = TAGS.iter().find(|(name, _)| markup.reads_tags() && starts_with(&characters[at..], name));
        let run = (markup.reads_markdown() && matches!(character, '*' | '_')).then(|| run(characters, at));
        let (token, length) = match (tag, run) {
            (Some(&(name, token)), _) => (token, name.len()),
            (None, Some(run)) => {
                let length = run.left;
                runs.push(run);
                (Token::Run(runs.len() - 1), length)
            }
            (None, None) => (Token::Character(character), 1),
        };
        tokens.push(token);
        at += length;
    }
    (tokens, runs)
}

fn starts_with(characters: &[char], name: &str) -> bool {
    characters.len() >= name.len()
        && characters.iter().zip(name.chars()).all(|(character, expected)| character.eq_ignore_ascii_case(&expected))
}

/// The run of delimiters starting at `at`, and whether it may open or close emphasis, by CommonMark's flanking rules:
/// a `_` inside a word, as in `snake_case`, does neither.
fn run(characters: &[char], at: usize) -> Run {
    let delimiter = characters[at];
    let length = characters[at..].iter().take_while(|&&character| character == delimiter).count();
    let before = at.checked_sub(1).map(|index| characters[index]);
    let after = characters.get(at + length).copied();
    let left_flanking = !is_space(after) && (!is_punctuation(after) || is_space(before) || is_punctuation(before));
    let right_flanking = !is_space(before) && (!is_punctuation(before) || is_space(after) || is_punctuation(after));
    let (can_open, can_close) = if delimiter == '_' {
        (left_flanking && (!right_flanking || is_punctuation(before)), right_flanking && (!left_flanking || is_punctuation(after)))
    } else {
        (left_flanking, right_flanking)
    };
    Run { delimiter, left: length, can_open, can_close, opens: Vec::new(), closes: Vec::new() }
}

/// The start and the end of the text count as spaces.
fn is_space(character: Option<char>) -> bool {
    character.is_none_or(char::is_whitespace)
}

fn is_punctuation(character: Option<char>) -> bool {
    character.is_some_and(|character| !character.is_alphanumeric() && !character.is_whitespace())
}

/// Each closing run matched with the nearest opening run of the same delimiter, two delimiters at a time while both
/// have two (bold), else one (italic); an opening run of the other delimiter between them can no longer match.
/// Each run is pushed and popped at most once, so the work stays linear.
fn matched(runs: Vec<Run>) -> Vec<Run> {
    let mut runs = runs;
    let mut openers: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for closer in 0..runs.len() {
        let kind = usize::from(runs[closer].delimiter == '_');
        while runs[closer].can_close
            && runs[closer].left > 0
            && let Some(&opener) = openers[kind].last()
        {
            let used = if runs[opener].left >= 2 && runs[closer].left >= 2 { 2 } else { 1 };
            let style = if used == 2 { Style::Bold } else { Style::Italic };
            runs[opener].left -= used;
            runs[opener].opens.push(style);
            runs[closer].left -= used;
            runs[closer].closes.push(style);
            if runs[opener].left == 0 {
                openers[kind].pop();
            }
            while openers[1 - kind].last().is_some_and(|&other| other > opener) {
                openers[1 - kind].pop();
            }
        }
        if runs[closer].can_open && runs[closer].left > 0 {
            openers[kind].push(closer);
        }
    }
    runs
}

/// The characters left once the markup is out, each with the mark of the tags and runs open around it: how many
/// of each style are open.
fn marked(tokens: &[Token], runs: &[Run]) -> Marked {
    let mut open = [0_usize; Style::ALL.len()];
    let mut text = String::new();
    let mut marks = Vec::new();
    let now = |open: [usize; Style::ALL.len()]| Mark {
        emphasis: Style::ALL
            .into_iter()
            .filter(|&style| open[style as usize] > 0)
            .fold(Emphasis::default(), |all, style| all | style.emphasis()),
        code: open[Style::Code as usize] > 0,
    };
    for token in tokens {
        let (closes, kept, opens): (&[Style], usize, &[Style]) = match token {
            Token::Character(character) => {
                text.push(*character);
                (&[], 1, &[])
            }
            Token::Open(style) => (&[], 0, std::slice::from_ref(style)),
            Token::Close(style) => (std::slice::from_ref(style), 0, &[]),
            Token::Run(index) => {
                let run = &runs[*index];
                text.extend(std::iter::repeat_n(run.delimiter, run.left));
                (&run.closes, run.left, &run.opens)
            }
        };
        for &style in closes {
            open[style as usize] = open[style as usize].saturating_sub(1);
        }
        marks.extend(std::iter::repeat_n(now(open), kept));
        for &style in opens {
            open[style as usize] += 1;
        }
    }
    Marked { text, marks }
}

/// An emphasis spelt one letter, for tests: `.` plain, `b` bold, `i` italic, `B` both.
#[cfg(test)]
pub(crate) fn letter(emphasis: Emphasis) -> char {
    match (emphasis.is_bold(), emphasis.is_italic()) {
        (false, false) => '.',
        (true, false) => 'b',
        (false, true) => 'i',
        (true, true) => 'B',
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text, and its characters' emphasis spelt as [`letter`] does.
    fn read(markup: Markup, text: &str) -> (String, String) {
        let marked = markup.read(text);
        (marked.text, marked.marks.into_iter().map(|mark| letter(mark.emphasis)).collect())
    }

    /// Its characters spelt `c` inside code, `.` outside.
    fn code(markup: Markup, text: &str) -> String {
        markup.read(text).marks.into_iter().map(|mark| if mark.code { 'c' } else { '.' }).collect()
    }

    fn expected(text: &str, emphasis: &str) -> (String, String) {
        (text.to_owned(), emphasis.to_owned())
    }

    #[test]
    fn bold_and_italic_tags_in_any_case_are_left_out_and_emphasize_their_text() {
        assert_eq!(read(Markup::Tags, "<b>a</b><STRONG>b</Strong><i>c</i><em>d</em>"), expected("abcd", "bbii"));
    }

    #[test]
    fn nested_tags_emphasize_both_ways() {
        assert_eq!(read(Markup::Tags, "<b>a<i>x</i></b>"), expected("ax", "bB"));
    }

    #[test]
    fn a_tag_left_open_goes_to_the_end_and_a_stray_closing_tag_is_left_out() {
        assert_eq!(read(Markup::Tags, "a</b><i>b c"), expected("ab c", ".iii"));
    }

    #[test]
    fn an_unknown_tag_or_a_tag_with_attributes_stays_as_written() {
        assert_eq!(read(Markup::Tags, "<u>a</u><b class=x>b").0, "<u>a</u><b class=x>b");
    }

    #[test]
    fn code_tags_in_any_case_are_left_out_and_mark_their_text_as_code_without_emphasis() {
        let source = "a <code>b</code> <CODE>c</Code>";

        assert_eq!(read(Markup::Tags, source), expected("a b c", "....."));
        assert_eq!(code(Markup::Tags, source), "..c.c");
    }

    #[test]
    fn code_inside_bold_keeps_it_bold() {
        assert_eq!(read(Markup::Tags, "<b><code>x</code>y</b>"), expected("xy", "bb"));
        assert_eq!(code(Markup::Tags, "<b><code>x</code>y</b>"), "c.");
    }

    #[test]
    fn nested_code_tags_end_at_the_last_closing_one() {
        assert_eq!(code(Markup::Tags, "<code>a<code>b</code>c</code>d"), "ccc.");
    }

    #[test]
    fn a_code_tag_left_open_or_closed_with_none_open_is_left_out() {
        assert_eq!(read(Markup::Tags, "a</code><code>b"), expected("ab", ".."));
        assert_eq!(code(Markup::Tags, "a</code><code>b"), ".c");
    }

    #[test]
    fn code_goes_on_across_a_line_end() {
        assert_eq!(code(Markup::Tags, "a<code>b\nc</code>d"), ".ccc.");
    }

    #[test]
    fn code_text_is_written_in_the_code_role_with_its_colours_and_emphasis() {
        let paint = Paint { role: Role::Label, colour: Some(crate::paint::Rgb::new(1, 2, 3)), fill: None };
        let mark = Mark { emphasis: Emphasis::BOLD, code: true };

        assert_eq!(mark.written(paint), vt_canvas::Style { role: Paint { role: Role::Code, ..paint }, emphasis: Emphasis::BOLD });
        assert_eq!(Mark::default().written(paint), vt_canvas::Style::from(paint));
    }

    #[test]
    fn a_renderer_reading_no_tags_shows_code_tags_as_written() {
        assert_eq!(read(Markup::Markdown, "<code>a</code>").0, "<code>a</code>");
    }

    #[test]
    fn markdown_double_delimiters_are_bold_and_single_ones_italic() {
        assert_eq!(read(Markup::Markdown, "**a** *b* __c__ _d_"), expected("a b c d", "b.i.b.i"));
    }

    #[test]
    fn italic_markdown_inside_bold_markdown_emphasizes_both_ways() {
        assert_eq!(read(Markup::Markdown, "**a *b* c**"), expected("a b c", "bbBbb"));
        assert_eq!(read(Markup::Markdown, "***a***"), expected("a", "B"));
    }

    #[test]
    fn an_unmatched_delimiter_stays_as_written() {
        assert_eq!(read(Markup::Markdown, "**a"), expected("**a", "..."));
        assert_eq!(read(Markup::Markdown, "**a*"), expected("*a", ".i"));
        assert_eq!(read(Markup::Markdown, "a * b"), expected("a * b", "....."));
    }

    #[test]
    fn an_underscore_inside_a_word_is_no_delimiter_but_an_asterisk_is() {
        assert_eq!(read(Markup::Markdown, "snake_case_word").0, "snake_case_word");
        assert_eq!(read(Markup::Markdown, "snake*case*word"), expected("snakecaseword", ".....iiii...."));
    }

    #[test]
    fn a_match_drops_the_other_delimiters_opening_between_its_ends() {
        assert_eq!(read(Markup::Markdown, "*a _b* c_").0, "a _b c_");
    }

    #[test]
    fn emphasis_goes_on_across_a_line_end() {
        assert_eq!(read(Markup::TagsAndMarkdown, "<b>a\nb</b> **c\nd**"), expected("a\nb c\nd", "bbb.bbb"));
    }

    #[test]
    fn a_renderer_reading_one_syntax_shows_the_other_as_written() {
        assert_eq!(read(Markup::Tags, "<b>a</b> **b**").0, "a **b**");
        assert_eq!(read(Markup::Markdown, "<b>a</b> **b**").0, "<b>a</b> b");
        assert_eq!(read(Markup::None, "<b>a</b> **b**").0, "<b>a</b> **b**");
    }

    #[test]
    fn markup_of_any_length_is_read_in_one_pass() {
        let text = "*_".repeat(100_000) + &"<b>".repeat(100_000);

        assert!(!Markup::TagsAndMarkdown.read(&text).text.contains('<'));
    }
}
