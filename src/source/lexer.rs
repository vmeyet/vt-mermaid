//! Helpers every kind's lexer shares: how far a run of text goes, the line a byte is on, keyword matching, either
//! exact or ignoring case (jison's `case-insensitive`), and the terminals every Langium grammar imports.

use super::{is_space, is_word};

/// Bytes before the first character matching `stop`, or the whole text.
pub(crate) fn until(text: &str, stop: impl Fn(char) -> bool) -> usize {
    text.find(stop).unwrap_or(text.len())
}

/// The line, from 1, the byte `at` of `text` is on.
pub(crate) fn line_of(text: &str, at: usize) -> usize {
    text[..at].matches('\n').count() + 1
}

/// A line end: a character JavaScript's `.` does not match.
pub(crate) fn is_line_end(char: char) -> bool {
    matches!(char, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Whether `text` starts with the ASCII `prefix`, in any case.
pub(crate) fn starts_with_ignoring_case(text: &str, prefix: &str) -> bool {
    text.as_bytes().get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// `text` after the ASCII `prefix`, written in any case.
pub(crate) fn strip_prefix_ignoring_case<'text>(text: &'text str, prefix: &str) -> Option<&'text str> {
    starts_with_ignoring_case(text, prefix).then(|| &text[prefix.len()..])
}

/// Keywords as the source writes them.
pub(crate) mod exact {
    use super::{at_word_boundary, spaced_mark};

    /// `word` and a word boundary, as jison adds one after a rule ending in a word character.
    pub(crate) fn keyword(text: &str, word: &str) -> Option<usize> {
        text.strip_prefix(word).filter(|after| at_word_boundary(after)).map(|_| word.len())
    }

    /// `word\s*"mark"\s*`.
    pub(crate) fn keyword_then(text: &str, word: &str, mark: char) -> Option<usize> {
        spaced_mark(text, text.strip_prefix(word)?, mark)
    }
}

/// Keywords in any case, for the lexers mermaid sets `case-insensitive`.
pub(crate) mod ignoring_case {
    use super::{at_word_boundary, spaced_mark, strip_prefix_ignoring_case};

    /// `word` and a word boundary, as jison adds one after a rule ending in a word character.
    pub(crate) fn keyword(text: &str, word: &str) -> Option<usize> {
        strip_prefix_ignoring_case(text, word).filter(|after| at_word_boundary(after)).map(|_| word.len())
    }

    /// `word\s*"mark"\s*`.
    pub(crate) fn keyword_then(text: &str, word: &str, mark: char) -> Option<usize> {
        spaced_mark(text, strip_prefix_ignoring_case(text, word)?, mark)
    }
}

/// The terminals of mermaid's `common.langium`, which every Langium grammar imports, their value converters, and the
/// cursor each grammar reads its tokens with.
pub(crate) mod langium {
    use super::{is_line_end, line_of, until};
    use crate::source::is_space;

    /// The token kinds a [`Cursor`] stops at: the line end statements finish on, and the end of the tokens.
    pub(crate) trait TokenKind: Copy + PartialEq {
        const NEWLINE: Self;
        const FINISHED: Self;
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) struct Token<K> {
        pub(crate) kind: K,
        pub(crate) start: usize,
        pub(crate) end: usize,
    }

    /// A token the grammar allows nowhere it is read, and the line it is on.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub(crate) struct Unexpected {
        pub(crate) line: usize,
        pub(crate) found: String,
    }

    /// The tokens of `text`, read one at a time from the first.
    #[derive(Debug)]
    pub(crate) struct Cursor<'a, K> {
        text: &'a str,
        tokens: &'a [Token<K>],
        at: usize,
    }

    impl<'a, K: TokenKind> Cursor<'a, K> {
        pub(crate) fn new(text: &'a str, tokens: &'a [Token<K>]) -> Self {
            Self { text, tokens, at: 0 }
        }

        pub(crate) fn peek(&self) -> K {
            self.token().kind
        }

        /// The token at hand; the last one is always `FINISHED`, so reading never runs past it.
        pub(crate) fn advance(&mut self) -> &'a str {
            let token = self.token();
            self.at = (self.at + 1).min(self.tokens.len().saturating_sub(1));
            &self.text[token.start..token.end]
        }

        fn token(&self) -> Token<K> {
            self.tokens.get(self.at).copied().unwrap_or(Token { kind: K::FINISHED, start: self.text.len(), end: self.text.len() })
        }

        pub(crate) fn expect(&mut self, kind: K) -> Result<&'a str, Unexpected> {
            if self.peek() == kind { Ok(self.advance()) } else { Err(self.unexpected()) }
        }

        /// The token at hand when it is `kind`.
        pub(crate) fn optional(&mut self, kind: K) -> Option<&'a str> {
            (self.peek() == kind).then(|| self.advance())
        }

        pub(crate) fn unexpected(&self) -> Unexpected {
            let token = self.token();
            let found = match token.kind {
                kind if kind == K::FINISHED => "end of text".to_owned(),
                kind if kind == K::NEWLINE => "line end".to_owned(),
                _ => format!("{:?}", &self.text[token.start..token.end]),
            };
            Unexpected { line: line_of(self.text, token.start), found }
        }

        /// `EOL`: line ends, or the end of the text.
        pub(crate) fn end_of_line(&mut self) -> Result<(), Unexpected> {
            if self.peek() != K::FINISHED {
                self.expect(K::NEWLINE)?;
                self.skip_newlines();
            }
            Ok(())
        }

        pub(crate) fn skip_newlines(&mut self) {
            while self.optional(K::NEWLINE).is_some() {}
        }
    }

    /// `ACC_DESCR`, `ACC_TITLE` or `TITLE`: `accDescr` then `:` and the rest of its line or `{…}`, `accTitle:` and the
    /// rest of its line, or `title`, alone or with the rest of its line; a line's rest ends before a comment.
    pub(crate) fn caption(rest: &str) -> Option<usize> {
        let taken = |after: &str| rest.len() - after.len();
        if let Some(after) = rest.strip_prefix("accDescr") {
            if let Some(length) = colon_line(after) {
                return Some(taken(after) + length);
            }
            let body = after.trim_start_matches(is_space).strip_prefix('{')?;
            return body.find('}').map(|close| taken(body) + close + 1);
        }
        if let Some(after) = rest.strip_prefix("accTitle") {
            return colon_line(after).map(|length| taken(after) + length);
        }
        let after = rest.strip_prefix("title")?;
        Some(taken(after) + if after.starts_with([' ', '\t']) { 1 + line_rest(&after[1..]) } else { 0 })
    }

    /// The text of a `title` caption as its converter leaves it: trimmed, each run of two blanks or more made one space;
    /// none for an accessibility caption.
    pub(crate) fn title_text(caption: &str) -> Option<String> {
        let mut text = String::new();
        let mut rest = caption.strip_prefix("title")?.trim_matches(is_space);
        while let Some(start) = rest.find([' ', '\t']) {
            let blanks = until(&rest[start..], |char| !matches!(char, ' ' | '\t'));
            text.push_str(&rest[..start]);
            text.push_str(if blanks > 1 { " " } else { &rest[start..=start] });
            rest = &rest[start + blanks..];
        }
        text.push_str(rest);
        Some(text)
    }

    /// `[\t ]*:` and the rest of its line.
    fn colon_line(text: &str) -> Option<usize> {
        let after = text.trim_start_matches([' ', '\t']).strip_prefix(':')?;
        Some(text.len() - after.len() + line_rest(after))
    }

    /// Bytes up to the line's end or its first `%%`.
    fn line_rest(text: &str) -> usize {
        let line = until(text, |char| matches!(char, '\n' | '\r'));
        text[..line].find("%%").unwrap_or(line)
    }

    /// `WHITESPACE`, `[\t ]+`.
    pub(crate) fn blanks(rest: &str) -> Option<usize> {
        Some(until(rest, |char| !matches!(char, ' ' | '\t'))).filter(|&length| length > 0)
    }

    /// `SINGLE_LINE_COMMENT`, `%%[^\n\r]*`.
    pub(crate) fn comment(rest: &str) -> Option<usize> {
        rest.starts_with("%%").then(|| until(rest, |char| matches!(char, '\n' | '\r')))
    }

    /// `STRING`: `"([^"\\]|\\.)*"` or the same in single quotes, where a backslash escapes any character but a line end.
    pub(crate) fn string(rest: &str) -> Option<usize> {
        let quote = rest.chars().next().filter(|char| matches!(char, '"' | '\''))?;
        let mut chars = rest.char_indices().skip(1);
        while let Some((at, char)) = chars.next() {
            match char {
                '\\' => {
                    chars.next().filter(|&(_, escaped)| !is_line_end(escaped))?;
                }
                _ if char == quote => return Some(at + 1),
                _ => {}
            }
        }
        None
    }

    /// A `STRING` without its quotes, each backslash escape replaced by the character it stands for.
    pub(crate) fn unquoted(written: &str) -> String {
        let inside = written.get(1..written.len() - 1).unwrap_or_default();
        let mut text = String::with_capacity(inside.len());
        let mut chars = inside.chars();
        while let Some(char) = chars.next() {
            text.push(if char == '\\' { escaped(chars.next().unwrap_or_default()) } else { char });
        }
        text
    }

    fn escaped(char: char) -> char {
        match char {
            'b' => '\u{8}',
            'f' => '\u{c}',
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            'v' => '\u{b}',
            '0' => '\0',
            _ => char,
        }
    }
}

fn at_word_boundary(after: &str) -> bool {
    after.chars().next().is_none_or(|char| !is_word(char))
}

/// The length of `text` up to the end of the `\s*"mark"\s*` that `after`, the end of `text`, starts with.
fn spaced_mark(text: &str, after: &str, mark: char) -> Option<usize> {
    let after_mark = after.trim_start_matches(is_space).strip_prefix(mark)?;
    Some(text.len() - after_mark.len() + until(after_mark, |char| !is_space(char)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn until_stops_before_the_first_match_or_runs_to_the_end() {
        assert_eq!(until("ab;c", |char| char == ';'), 2);
        assert_eq!(until("abc", |char| char == ';'), 3);
    }

    #[test]
    fn lines_are_counted_from_one() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 4), 3);
    }

    #[test]
    fn an_exact_keyword_keeps_its_case_and_ends_at_a_word_boundary() {
        assert_eq!(exact::keyword("end;", "end"), Some(3));
        assert_eq!(exact::keyword("end", "end"), Some(3));
        assert_eq!(exact::keyword("End", "end"), None);
        assert_eq!(exact::keyword("ending", "end"), None);
        assert_eq!(exact::keyword("end_", "end"), None);
    }

    #[test]
    fn a_keyword_ignoring_case_matches_any_case_and_ends_at_a_word_boundary() {
        assert_eq!(ignoring_case::keyword("END é", "end"), Some(3));
        assert_eq!(ignoring_case::keyword("Endé", "end"), Some(3));
        assert_eq!(ignoring_case::keyword("eNd2", "end"), None);
        assert_eq!(ignoring_case::keyword("en", "end"), None);
    }

    #[test]
    fn a_keyword_then_its_mark_takes_the_spaces_around_the_mark() {
        assert_eq!(exact::keyword_then("accTitle : x", "accTitle", ':'), Some(11));
        assert_eq!(exact::keyword_then("accTitle x", "accTitle", ':'), None);
        assert_eq!(ignoring_case::keyword_then("ACCDESCR{x", "accDescr", '{'), Some(9));
        assert_eq!(ignoring_case::keyword_then("acc", "accDescr", '{'), None);
    }

    #[test]
    fn a_prefix_ignoring_case_is_compared_as_ascii() {
        assert_eq!(strip_prefix_ignoring_case("AS b", "as"), Some(" b"));
        assert_eq!(strip_prefix_ignoring_case("a", "as"), None);
        assert!(!starts_with_ignoring_case("ä", "a"));
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Word,
        Newline,
        Finished,
    }

    impl langium::TokenKind for Kind {
        const NEWLINE: Self = Self::Newline;
        const FINISHED: Self = Self::Finished;
    }

    const TEXT: &str = "a\n\nb";
    const TOKENS: [langium::Token<Kind>; 5] = [
        langium::Token { kind: Kind::Word, start: 0, end: 1 },
        langium::Token { kind: Kind::Newline, start: 1, end: 2 },
        langium::Token { kind: Kind::Newline, start: 2, end: 3 },
        langium::Token { kind: Kind::Word, start: 3, end: 4 },
        langium::Token { kind: Kind::Finished, start: 4, end: 4 },
    ];

    #[test]
    fn a_cursor_reads_the_text_of_each_token_and_stays_on_the_last() {
        let mut cursor = langium::Cursor::new(TEXT, &TOKENS);

        assert_eq!(cursor.expect(Kind::Word), Ok("a"));
        cursor.end_of_line().unwrap();
        assert_eq!(cursor.optional(Kind::Word), Some("b"));
        assert_eq!((cursor.advance(), cursor.advance(), cursor.peek()), ("", "", Kind::Finished));
        assert_eq!(cursor.end_of_line(), Ok(()));
    }

    #[test]
    fn a_cursor_without_tokens_is_at_the_end_of_the_text() {
        let cursor = langium::Cursor::<Kind>::new(TEXT, &[]);

        assert_eq!(cursor.peek(), Kind::Finished);
        assert_eq!(cursor.unexpected(), langium::Unexpected { line: 3, found: "end of text".to_owned() });
    }

    #[test]
    fn an_unexpected_token_is_named_by_its_quoted_text() {
        let mut cursor = langium::Cursor::new(TEXT, &TOKENS);

        assert_eq!(cursor.expect(Kind::Newline), Err(langium::Unexpected { line: 1, found: "\"a\"".to_owned() }));
    }

    #[test]
    fn an_unexpected_line_end_is_named_as_such() {
        let mut cursor = langium::Cursor::new(TEXT, &TOKENS[1..]);

        assert_eq!(cursor.expect(Kind::Word), Err(langium::Unexpected { line: 1, found: "line end".to_owned() }));
    }

    #[test]
    fn an_unexpected_end_is_named_with_the_last_line() {
        let mut cursor = langium::Cursor::new(TEXT, &TOKENS[4..]);

        assert_eq!(cursor.expect(Kind::Word), Err(langium::Unexpected { line: 3, found: "end of text".to_owned() }));
    }

    #[test]
    fn a_title_caption_is_trimmed_with_each_run_of_spaces_made_one() {
        assert_eq!(langium::title_text("title  My \t diagram\tof  mine "), Some("My diagram\tof mine".to_owned()));
        assert_eq!(langium::title_text("title"), Some(String::new()));
        assert_eq!(langium::title_text("accTitle: a"), None);
    }
}
