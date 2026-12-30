//! The cursor every kind's grammar reads its tokens with: it peeks, takes and expects tokens, and names the token it did
//! not expect.

use std::fmt;

use super::lexer::line_of;
use crate::error::Error;

/// A kind of token: the one every lexer ends its tokens on, and how an error names each one.
pub(crate) trait TokenKind: Copy + PartialEq {
    /// The kind of the last token, which every lexer adds at the end of the text.
    const FINISHED: Self;

    /// How an error names an unexpected token of this kind, written `text`: its quoted text, or the end of the text.
    fn found(self, text: &str) -> String {
        if self == Self::FINISHED { "end of text".to_owned() } else { format!("{text:?}") }
    }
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

impl fmt::Display for Unexpected {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unexpected {} on line {}", self.found, self.line)
    }
}

impl From<Unexpected> for Error {
    fn from(unexpected: Unexpected) -> Self {
        Self::Invalid { reason: unexpected.to_string() }
    }
}

/// The tokens of `text`, read one at a time from the first; a copy marks a place to read from again.
#[derive(Debug, Clone, Copy)]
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
        self.peek_at(0)
    }

    /// The kind of the token `ahead` tokens after the one at hand.
    pub(crate) fn peek_at(&self, ahead: usize) -> K {
        self.tokens.get(self.at + ahead).map_or(K::FINISHED, |token| token.kind)
    }

    /// The token at hand; the last one is always `FINISHED`, so reading never runs past it.
    pub(crate) fn advance(&mut self) -> &'a str {
        let token = self.token();
        self.advance_by(1);
        &self.text[token.start..token.end]
    }

    /// Reads past the next `count` tokens, never past the last.
    pub(crate) fn advance_by(&mut self, count: usize) {
        self.at = (self.at + count).min(self.tokens.len().saturating_sub(1));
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

    /// Items apart by `comma`, each one or more tokens `is_piece` accepts, with their commas and without what the lexer skips.
    pub(crate) fn joined(&mut self, is_piece: impl Fn(K) -> bool, comma: K) -> Result<String, Unexpected> {
        let mut joined = String::new();
        loop {
            if !is_piece(self.peek()) {
                return Err(self.unexpected());
            }
            while is_piece(self.peek()) {
                joined.push_str(self.advance());
            }
            let Some(comma) = self.optional(comma) else { return Ok(joined) };
            joined.push_str(comma);
        }
    }

    /// The text read since `mark`, from the token at hand there to the end of the last token read.
    pub(crate) fn since(&self, mark: Self) -> &'a str {
        let start = mark.token().start;
        let end = self.tokens.get(self.at.saturating_sub(1)).map_or(start, |token| token.end);
        &self.text[start..end]
    }

    pub(crate) fn unexpected(&self) -> Unexpected {
        let token = self.token();
        Unexpected { line: line_of(self.text, token.start), found: token.kind.found(&self.text[token.start..token.end]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Word,
        Newline,
        Finished,
    }

    impl TokenKind for Kind {
        const FINISHED: Self = Self::Finished;
    }

    const TEXT: &str = "a\n\nb";
    const TOKENS: [Token<Kind>; 5] = [
        Token { kind: Kind::Word, start: 0, end: 1 },
        Token { kind: Kind::Newline, start: 1, end: 2 },
        Token { kind: Kind::Newline, start: 2, end: 3 },
        Token { kind: Kind::Word, start: 3, end: 4 },
        Token { kind: Kind::Finished, start: 4, end: 4 },
    ];

    #[test]
    fn a_cursor_reads_the_text_of_each_token_and_stays_on_the_last() {
        let mut cursor = Cursor::new(TEXT, &TOKENS);

        assert_eq!(cursor.expect(Kind::Word), Ok("a"));
        assert_eq!(cursor.optional(Kind::Word), None);
        assert_eq!((cursor.advance(), cursor.advance(), cursor.advance()), ("\n", "\n", "b"));
        assert_eq!((cursor.advance(), cursor.advance(), cursor.peek()), ("", "", Kind::Finished));
    }

    #[test]
    fn a_cursor_peeks_ahead_up_to_past_the_last_token() {
        let cursor = Cursor::new(TEXT, &TOKENS);

        assert_eq!((cursor.peek_at(1), cursor.peek_at(3), cursor.peek_at(9)), (Kind::Newline, Kind::Word, Kind::Finished));
    }

    #[test]
    fn a_cursor_without_tokens_is_at_the_end_of_the_text() {
        let cursor = Cursor::<Kind>::new(TEXT, &[]);

        assert_eq!(cursor.peek(), Kind::Finished);
        assert_eq!(cursor.unexpected(), Unexpected { line: 3, found: "end of text".to_owned() });
    }

    #[test]
    fn the_text_since_a_mark_spans_the_tokens_read_after_it() {
        let mut cursor = Cursor::new(TEXT, &TOKENS);
        cursor.advance();
        let mark = cursor;
        cursor.advance();
        cursor.advance();
        cursor.advance();

        assert_eq!(cursor.since(mark), "\n\nb");
    }

    #[test]
    fn an_unexpected_token_is_named_by_its_kind() {
        let mut cursor = Cursor::new(TEXT, &TOKENS);

        assert_eq!(cursor.expect(Kind::Newline), Err(Unexpected { line: 1, found: "\"a\"".to_owned() }));
    }

    #[test]
    fn an_unexpected_end_is_named_with_the_last_line() {
        let mut cursor = Cursor::new(TEXT, &TOKENS[4..]);

        assert_eq!(cursor.expect(Kind::Word), Err(Unexpected { line: 3, found: "end of text".to_owned() }));
    }

    #[test]
    fn an_unexpected_token_is_refused_with_its_line_and_name() {
        let unexpected = Unexpected { line: 2, found: "\"b\"".to_owned() };

        assert_eq!(Error::from(unexpected), Error::Invalid { reason: "unexpected \"b\" on line 2".to_owned() });
    }
}
