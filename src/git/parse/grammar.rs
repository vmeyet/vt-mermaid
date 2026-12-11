//! Mermaid's gitGraph grammar (`gitGraph.langium`), read top-down as its parser reads it, each value converted as its
//! value converter does.
//!
//! Each statement ends at a line end, or at the end of the text; the first may share the header's line.

use super::Invalid;
use super::db::{Options, Statement};
use super::lexer::{CommitType, Kind, Token};
use crate::source::lexer::langium::{title_text, unquoted};
use crate::source::lexer::line_of;

/// The options each statement takes, a bare string being a commit's message.
const COMMIT_OPTIONS: [Kind; 5] = [Kind::Id, Kind::Message, Kind::Str, Kind::Tag, Kind::Type];
const MERGE_OPTIONS: [Kind; 3] = [Kind::Id, Kind::Tag, Kind::Type];
const CHERRY_PICK_OPTIONS: [Kind; 3] = [Kind::Id, Kind::Tag, Kind::Parent];

/// The statements of `tokens`, read from `text`, in the order written; accessibility statements are read and left out.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Vec<Statement>, Invalid> {
    let mut parser = Parser { text, tokens, at: 0, statements: Vec::new() };
    parser.diagram()?;
    Ok(parser.statements)
}

#[derive(Debug)]
struct Parser<'a> {
    text: &'a str,
    tokens: &'a [Token],
    at: usize,
    statements: Vec<Statement>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Kind {
        self.token().kind
    }

    /// The token at hand; the last one is always `Finished`, so reading never runs past it.
    fn advance(&mut self) -> &'a str {
        let token = self.token();
        self.at = (self.at + 1).min(self.tokens.len().saturating_sub(1));
        &self.text[token.start..token.end]
    }

    fn token(&self) -> Token {
        self.tokens.get(self.at).copied().unwrap_or(Token { kind: Kind::Finished, start: self.text.len(), end: self.text.len() })
    }

    fn expect(&mut self, kind: Kind) -> Result<&'a str, Invalid> {
        if self.peek() == kind { Ok(self.advance()) } else { Err(self.unexpected()) }
    }

    /// The token at hand when it is `kind`.
    fn optional(&mut self, kind: Kind) -> Option<&'a str> {
        (self.peek() == kind).then(|| self.advance())
    }

    fn unexpected(&self) -> Invalid {
        let token = self.token();
        let found = match token.kind {
            Kind::Finished => "end of text".to_owned(),
            Kind::Newline => "line end".to_owned(),
            _ => format!("{:?}", &self.text[token.start..token.end]),
        };
        Invalid::Unexpected { line: line_of(self.text, token.start), found }
    }

    /// `NEWLINE* ('gitGraph' | 'gitGraph' ':' | 'gitGraph:' | 'gitGraph' Direction ':') (NEWLINE |
    /// TitleAndAccessibilities | Statement)*`, each statement up to its `EOL`.
    fn diagram(&mut self) -> Result<(), Invalid> {
        self.skip_newlines();
        self.header()?;
        loop {
            let statement = match self.peek() {
                Kind::Finished => return Ok(()),
                Kind::Newline => {
                    self.advance();
                    continue;
                }
                Kind::Caption => title_text(self.advance()).map(Statement::Title),
                Kind::Commit => Some(self.commit()?),
                Kind::Branch => Some(self.branch()?),
                Kind::Merge => Some(self.merge()?),
                Kind::Checkout => Some(self.checkout()?),
                Kind::CherryPick => Some(self.cherry_pick()?),
                _ => return Err(self.unexpected()),
            };
            self.end_of_line()?;
            self.statements.extend(statement);
        }
    }

    fn header(&mut self) -> Result<(), Invalid> {
        if self.optional(Kind::HeaderColon).is_some() {
            return Ok(());
        }
        self.expect(Kind::Header)?;
        if let Kind::Direction(direction) = self.peek() {
            self.advance();
            self.expect(Kind::Colon)?;
            self.statements.push(Statement::Direction(direction));
        } else {
            self.optional(Kind::Colon);
        }
        Ok(())
    }

    /// `EOL`: line ends, or the end of the text.
    fn end_of_line(&mut self) -> Result<(), Invalid> {
        if self.peek() != Kind::Finished {
            self.expect(Kind::Newline)?;
            self.skip_newlines();
        }
        Ok(())
    }

    fn skip_newlines(&mut self) {
        while self.optional(Kind::Newline).is_some() {}
    }

    /// `'commit' (CommitOption)*`.
    fn commit(&mut self) -> Result<Statement, Invalid> {
        self.advance();
        Ok(Statement::Commit(self.options(&COMMIT_OPTIONS)?))
    }

    /// `'branch' BranchName ('order:' INT)?`.
    fn branch(&mut self) -> Result<Statement, Invalid> {
        self.advance();
        Ok(Statement::Branch { name: self.branch_name()?, order: self.order()? })
    }

    /// `'merge' BranchName (MergeOption)*`.
    fn merge(&mut self) -> Result<Statement, Invalid> {
        self.advance();
        Ok(Statement::Merge { branch: self.branch_name()?, options: self.options(&MERGE_OPTIONS)? })
    }

    /// `('checkout' | 'switch') BranchName`.
    fn checkout(&mut self) -> Result<Statement, Invalid> {
        self.advance();
        Ok(Statement::Checkout(self.branch_name()?))
    }

    /// `'cherry-pick' (CherryPickOption)*`.
    fn cherry_pick(&mut self) -> Result<Statement, Invalid> {
        self.advance();
        Ok(Statement::CherryPick(self.options(&CHERRY_PICK_OPTIONS)?))
    }

    /// `REFERENCE | STRING`.
    fn branch_name(&mut self) -> Result<String, Invalid> {
        match self.peek() {
            Kind::Reference => Ok(self.advance().to_owned()),
            Kind::Str => Ok(unquoted(self.advance())),
            _ => Err(self.unexpected()),
        }
    }

    /// `('order:' INT)?`, 0 when absent and saturating past [`u64::MAX`].
    fn order(&mut self) -> Result<u64, Invalid> {
        if self.optional(Kind::Order).is_none() {
            return Ok(0);
        }
        Ok(self.expect(Kind::Int)?.parse().unwrap_or(u64::MAX))
    }

    /// Any of the `allowed` options, a value given twice keeping the last and tags adding up; an empty id or parent is
    /// none, as mermaid reads it.
    fn options(&mut self, allowed: &[Kind]) -> Result<Options, Invalid> {
        let mut options = Options::default();
        while allowed.contains(&self.peek()) {
            match self.peek() {
                Kind::Type => options.commit_type = Some(self.commit_type()?),
                Kind::Str => options.message = Some(unquoted(self.advance())),
                Kind::Message => options.message = Some(self.option_value()?),
                Kind::Tag => options.tags.push(self.option_value()?),
                Kind::Id => options.id = Some(self.option_value()?).filter(|id| !id.is_empty()),
                Kind::Parent => options.parent = Some(self.option_value()?).filter(|parent| !parent.is_empty()),
                _ => break,
            }
        }
        Ok(options)
    }

    /// The option keyword at hand, then its `STRING`.
    fn option_value(&mut self) -> Result<String, Invalid> {
        self.advance();
        Ok(unquoted(self.expect(Kind::Str)?))
    }

    /// `'type:' ('NORMAL' | 'REVERSE' | 'HIGHLIGHT')`.
    fn commit_type(&mut self) -> Result<CommitType, Invalid> {
        self.advance();
        let Kind::CommitType(commit_type) = self.peek() else { return Err(self.unexpected()) };
        self.advance();
        Ok(commit_type)
    }
}

#[cfg(test)]
mod tests {
    use super::super::lexer::{Direction, tokens};
    use super::*;

    fn statements(text: &str) -> Result<Vec<Statement>, Invalid> {
        parse(text, &tokens(text)?)
    }

    #[test]
    fn the_header_may_end_with_a_colon_and_name_a_direction_before_it() {
        for text in ["gitGraph\n", "gitGraph:\n", "gitGraph :\n"] {
            assert_eq!(statements(text), Ok(Vec::new()), "{text:?}");
        }
        assert_eq!(statements("gitGraph BT:\n"), Ok(vec![Statement::Direction(Direction::BottomTop)]));
        assert_eq!(statements("gitGraph LR\n"), Err(Invalid::Unexpected { line: 1, found: "line end".to_owned() }));
    }

    #[test]
    fn a_commit_keeps_the_last_of_each_option_and_every_tag() {
        let read = statements("gitGraph\n  commit id: \"a\" \"m\" tag: \"t1\" id: 'b' type: REVERSE msg: \"n\\\"\" tag: \"t2\"\n");

        let options = Options {
            id: Some("b".to_owned()),
            message: Some("n\"".to_owned()),
            tags: vec!["t1".to_owned(), "t2".to_owned()],
            commit_type: Some(CommitType::Reverse),
            parent: None,
        };
        assert_eq!(read, Ok(vec![Statement::Commit(options)]));
    }

    #[test]
    fn branch_merge_checkout_and_cherry_pick_read_their_branch_and_options() {
        let read = statements(
            "gitGraph\n  branch \"a b\" order: 2\n  switch a/b\n  merge a type: HIGHLIGHT\n  cherry-pick id: \"x\" parent: \"y\"\n",
        );

        assert_eq!(
            read,
            Ok(vec![
                Statement::Branch { name: "a b".to_owned(), order: 2 },
                Statement::Checkout("a/b".to_owned()),
                Statement::Merge {
                    branch: "a".to_owned(),
                    options: Options { commit_type: Some(CommitType::Highlight), ..Options::default() }
                },
                Statement::CherryPick(Options { id: Some("x".to_owned()), parent: Some("y".to_owned()), ..Options::default() }),
            ])
        );
    }

    #[test]
    fn an_order_is_a_number_saturating_past_the_largest() {
        assert_eq!(
            statements("gitGraph\n  branch a order: 99999999999999999999\n"),
            Ok(vec![Statement::Branch { name: "a".to_owned(), order: u64::MAX }])
        );
        assert_eq!(statements("gitGraph\n  branch a order: xyz\n"), Err(Invalid::Unexpected { line: 2, found: "\"xyz\"".to_owned() }));
    }

    #[test]
    fn the_first_statement_may_share_the_header_line_and_each_ends_a_line() {
        assert_eq!(statements("gitGraph commit"), Ok(vec![Statement::Commit(Options::default())]));
        assert_eq!(statements("gitGraph\n  commit commit\n"), Err(Invalid::Unexpected { line: 2, found: "\"commit\"".to_owned() }));
        assert_eq!(statements("gitGraph\n  merge type: NORMAL\n"), Err(Invalid::Unexpected { line: 2, found: "\"type:\"".to_owned() }));
    }

    #[test]
    fn a_title_is_kept_and_accessibility_captions_left_out() {
        let read = statements("gitGraph\n  title  A  title \n  accTitle: x\n  accDescr {\n y\n }\n");

        assert_eq!(read, Ok(vec![Statement::Title("A title".to_owned())]));
    }
}
