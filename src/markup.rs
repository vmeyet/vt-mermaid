//! Emphasis written in a label, as HTML tags or Markdown: left out of the text, kept as each character's mark.
//! A `<code>` tag is left out too, its text marked as code.

use std::ops::BitOr;

use vt_canvas::Emphasis;

use crate::Role;

/// The emphasis a label's renderer in mermaid shows as bold, italic, struck through or underlined; what it does not read
/// shows as written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Markup {
    /// Nothing: the label shows as written.
    None,
    /// `<b>` and `<strong>` bold, `<i>` and `<em>` italic, `<s>`, `<del>` and `<strike>` struck through, `<u>` and `<ins>`
    /// underlined, `<code>` code, in any case, as an HTML label shows them.
    Tags,
    /// `**bold**` and `__bold__`, `*italic*` and `_italic_`, as mermaid's Markdown (marked) reads them.
    Markdown,
    TagsAndMarkdown,
}

/// Text with its markup left out, and the mark of each of its characters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Marked {
    pub(crate) text: String,
    /// One for each character of `text`, in order.
    pub(crate) marks: Vec<Mark>,
}

/// What is set on one of a label's characters: its emphasis, and the role it is drawn for instead of the label's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub(crate) struct Mark {
    pub(crate) emphasis: Emphasis,
    pub(crate) role: Option<Role>,
}

impl BitOr for Mark {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        Self { emphasis: self.emphasis | other.emphasis, role: self.role.or(other.role) }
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

    /// An HTML label: mermaid's renderer reads its tags.
    pub(crate) fn reads_tags(self) -> bool {
        matches!(self, Self::Tags | Self::TagsAndMarkdown)
    }

    fn reads_markdown(self) -> bool {
        matches!(self, Self::Markdown | Self::TagsAndMarkdown)
    }
}

/// Declares `MarkKind` and its `ALL` from one list, so no kind is left out of the open counts `marked` keeps.
macro_rules! kinds {
    ($($kind:ident),+) => {
        /// What a tag or a run of delimiters marks its text as.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum MarkKind {
            $($kind),+
        }

        impl MarkKind {
            const ALL: [Self; [$(MarkKind::$kind),+].len()] = [$(Self::$kind),+];
        }
    };
}

kinds!(Bold, Italic, Strikethrough, Underline, Code);

impl MarkKind {
    fn mark(self) -> Mark {
        match self {
            Self::Bold => Mark { emphasis: Emphasis::BOLD, ..Mark::default() },
            Self::Italic => Mark { emphasis: Emphasis::ITALIC, ..Mark::default() },
            Self::Strikethrough => Mark { emphasis: Emphasis::STRIKETHROUGH, ..Mark::default() },
            Self::Underline => Mark { emphasis: Emphasis::UNDERLINE, ..Mark::default() },
            Self::Code => Mark { role: Some(Role::Code), ..Mark::default() },
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Token {
    Character(char),
    Open(MarkKind),
    Close(MarkKind),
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
    opens: Vec<MarkKind>,
    closes: Vec<MarkKind>,
}

const TAGS: [(&str, Token); 20] = [
    ("<b>", Token::Open(MarkKind::Bold)),
    ("</b>", Token::Close(MarkKind::Bold)),
    ("<strong>", Token::Open(MarkKind::Bold)),
    ("</strong>", Token::Close(MarkKind::Bold)),
    ("<i>", Token::Open(MarkKind::Italic)),
    ("</i>", Token::Close(MarkKind::Italic)),
    ("<em>", Token::Open(MarkKind::Italic)),
    ("</em>", Token::Close(MarkKind::Italic)),
    ("<s>", Token::Open(MarkKind::Strikethrough)),
    ("</s>", Token::Close(MarkKind::Strikethrough)),
    ("<del>", Token::Open(MarkKind::Strikethrough)),
    ("</del>", Token::Close(MarkKind::Strikethrough)),
    ("<strike>", Token::Open(MarkKind::Strikethrough)),
    ("</strike>", Token::Close(MarkKind::Strikethrough)),
    ("<u>", Token::Open(MarkKind::Underline)),
    ("</u>", Token::Close(MarkKind::Underline)),
    ("<ins>", Token::Open(MarkKind::Underline)),
    ("</ins>", Token::Close(MarkKind::Underline)),
    ("<code>", Token::Open(MarkKind::Code)),
    ("</code>", Token::Close(MarkKind::Code)),
];

/// The text as characters, the tags `markup` reads and its runs of Markdown delimiters, those apart.
fn tokens(characters: &[char], markup: Markup) -> (Vec<Token>, Vec<Run>) {
    let mut tokens = Vec::with_capacity(characters.len());
    let mut runs = Vec::new();
    let mut at = 0;
    while let Some(&character) = characters.get(at) {
        let tag =
            (character == '<' && markup.reads_tags()).then(|| TAGS.iter().find(|(name, _)| starts_with(&characters[at..], name))).flatten();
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
        let delimiter = usize::from(runs[closer].delimiter == '_');
        while runs[closer].can_close
            && runs[closer].left > 0
            && let Some(&opener) = openers[delimiter].last()
        {
            let used = if runs[opener].left >= 2 && runs[closer].left >= 2 { 2 } else { 1 };
            let kind = if used == 2 { MarkKind::Bold } else { MarkKind::Italic };
            runs[opener].left -= used;
            runs[opener].opens.push(kind);
            runs[closer].left -= used;
            runs[closer].closes.push(kind);
            if runs[opener].left == 0 {
                openers[delimiter].pop();
            }
            while openers[1 - delimiter].last().is_some_and(|&other| other > opener) {
                openers[1 - delimiter].pop();
            }
        }
        if runs[closer].can_open && runs[closer].left > 0 {
            openers[delimiter].push(closer);
        }
    }
    runs
}

/// The characters left once the markup is out, each with the mark of the tags and runs open around it: how many
/// of each kind are open.
fn marked(tokens: &[Token], runs: &[Run]) -> Marked {
    let mut open = [0_usize; MarkKind::ALL.len()];
    let mut text = String::new();
    let mut marks = Vec::new();
    let mark_of = |open: [usize; MarkKind::ALL.len()]| {
        MarkKind::ALL.into_iter().filter(|&kind| open[kind as usize] > 0).fold(Mark::default(), |mark, kind| mark | kind.mark())
    };
    for token in tokens {
        let (closes, kept, opens): (&[MarkKind], usize, &[MarkKind]) = match token {
            Token::Character(character) => {
                text.push(*character);
                (&[], 1, &[])
            }
            Token::Open(kind) => (&[], 0, std::slice::from_ref(kind)),
            Token::Close(kind) => (std::slice::from_ref(kind), 0, &[]),
            Token::Run(index) => {
                let run = &runs[*index];
                text.extend(std::iter::repeat_n(run.delimiter, run.left));
                (&run.closes, run.left, &run.opens)
            }
        };
        for &kind in closes {
            open[kind as usize] = open[kind as usize].saturating_sub(1);
        }
        marks.extend(std::iter::repeat_n(mark_of(open), kept));
        for &kind in opens {
            open[kind as usize] += 1;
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

    /// Its characters spelt `s` struck through, `u` underlined, `S` both, `.` neither.
    fn struck_or_underlined(markup: Markup, text: &str) -> String {
        let letter = |emphasis: Emphasis| match (emphasis.is_strikethrough(), emphasis.is_underline()) {
            (false, false) => '.',
            (true, false) => 's',
            (false, true) => 'u',
            (true, true) => 'S',
        };
        markup.read(text).marks.into_iter().map(|mark| letter(mark.emphasis)).collect()
    }

    /// Its characters spelt `c` inside code, `.` outside.
    fn code(markup: Markup, text: &str) -> String {
        markup.read(text).marks.into_iter().map(|mark| if mark.role == Some(Role::Code) { 'c' } else { '.' }).collect()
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
        assert_eq!(read(Markup::Tags, "<sup>a</sup><b class=x>b").0, "<sup>a</sup><b class=x>b");
    }

    #[test]
    fn strikethrough_tags_in_any_case_are_left_out_and_strike_their_text_through() {
        let source = "<s>a</s><DEL>b</Del><strike>c</strike>d";

        assert_eq!(read(Markup::Tags, source), expected("abcd", "...."));
        assert_eq!(struck_or_underlined(Markup::Tags, source), "sss.");
    }

    #[test]
    fn underline_tags_in_any_case_are_left_out_and_underline_their_text() {
        let source = "<u>a</u><INS>b</Ins>c";

        assert_eq!(read(Markup::Tags, source), expected("abc", "..."));
        assert_eq!(struck_or_underlined(Markup::Tags, source), "uu.");
    }

    #[test]
    fn strikethrough_and_underline_nest_with_each_other_and_with_bold() {
        let source = "<b><s>a<u>b</u></s></b>c";

        assert_eq!(read(Markup::Tags, source), expected("abc", "bb."));
        assert_eq!(struck_or_underlined(Markup::Tags, source), "sS.");
    }

    #[test]
    fn code_inside_strikethrough_keeps_it_struck_through() {
        let source = "<del><code>x</code>y</del>";

        assert_eq!(struck_or_underlined(Markup::Tags, source), "ss");
        assert_eq!(code(Markup::Tags, source), "c.");
    }

    #[test]
    fn markdown_strikethrough_stays_as_written() {
        assert_eq!(read(Markup::Markdown, "~~a~~ ~b~").0, "~~a~~ ~b~");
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
