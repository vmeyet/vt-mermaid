//! Helpers every kind's lexer shares: how far a run of text goes, the line a byte is on, and keyword matching, either
//! exact or ignoring case (jison's `case-insensitive`).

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
}
