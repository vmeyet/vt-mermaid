//! Mermaid's architecture grammar (`architecture.langium`), read top-down as its LL parser reads it, each value
//! converted as its value converter does.
//!
//! Each statement ends at a line end, or at the end of the text; the first may share the header's line.

use super::Invalid;
use super::db::{Alignment, Axis, Edge, End, Group, Icon, Node, NodeKind, Statements};
use super::lexer::{Kind, Side, Token};
use crate::source::is_space;
use crate::source::lexer::line_of;

/// The statements of `tokens`, read from `text`.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Statements, Invalid> {
    let mut parser = Parser { text, tokens, at: 0, statements: Statements::default() };
    parser.diagram()?;
    Ok(parser.statements)
}

#[derive(Debug)]
struct Parser<'a> {
    text: &'a str,
    tokens: &'a [Token],
    at: usize,
    statements: Statements,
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

    /// `NEWLINE* 'architecture-beta' (NEWLINE | TitleAndAccessibilities | Statement)*`.
    fn diagram(&mut self) -> Result<(), Invalid> {
        self.skip_newlines();
        self.expect(Kind::Header)?;
        loop {
            match self.peek() {
                Kind::Finished => return Ok(()),
                Kind::Newline => {
                    self.advance();
                }
                Kind::Caption => {
                    if let Some(title) = self.advance().strip_prefix("title") {
                        self.statements.title = Some(title.trim_matches(is_space).to_owned());
                    }
                    self.end_of_line()?;
                }
                Kind::Group => self.group()?,
                Kind::Service => self.service()?,
                Kind::Junction => self.junction()?,
                Kind::Align => self.alignment()?,
                Kind::Id => self.edge()?,
                _ => return Err(self.unexpected()),
            }
        }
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

    /// `'group' ID ARCH_ICON? ARCH_TITLE? ('in' ID)? EOL`.
    fn group(&mut self) -> Result<(), Invalid> {
        self.advance();
        let id = self.expect(Kind::Id)?.to_owned();
        let icon = self.optional(Kind::Icon).map(icon_name);
        let title = self.optional(Kind::Title).map(title);
        let parent = self.parent()?;
        self.end_of_line()?;
        self.statements.groups.push(Group { id, icon, title, parent });
        Ok(())
    }

    /// `'service' ID (STRING | ARCH_ICON)? ARCH_TITLE? ('in' ID)? EOL`.
    fn service(&mut self) -> Result<(), Invalid> {
        self.advance();
        let id = self.expect(Kind::Id)?.to_owned();
        let icon = match self.peek() {
            Kind::Str => Some(Icon::Text(unquoted(self.advance()))),
            Kind::Icon => Some(Icon::Named(icon_name(self.advance()))),
            _ => None,
        };
        let title = self.optional(Kind::Title).map(title);
        let group = self.parent()?;
        self.end_of_line()?;
        self.statements.services.push(Node { id, kind: NodeKind::Service { icon, title }, group });
        Ok(())
    }

    /// `'junction' ID ('in' ID)? EOL`.
    fn junction(&mut self) -> Result<(), Invalid> {
        self.advance();
        let id = self.expect(Kind::Id)?.to_owned();
        let group = self.parent()?;
        self.end_of_line()?;
        self.statements.junctions.push(Node { id, kind: NodeKind::Junction, group });
        Ok(())
    }

    /// `('in' ID)?`.
    fn parent(&mut self) -> Result<Option<String>, Invalid> {
        if self.optional(Kind::In).is_none() {
            return Ok(None);
        }
        Ok(Some(self.expect(Kind::Id)?.to_owned()))
    }

    /// `'align' ('row' | 'column') ID ID+ EOL`.
    fn alignment(&mut self) -> Result<(), Invalid> {
        self.advance();
        let axis = match self.peek() {
            Kind::Row => Axis::Row,
            Kind::Column => Axis::Column,
            _ => return Err(self.unexpected()),
        };
        self.advance();
        let mut members = vec![self.expect(Kind::Id)?.to_owned(), self.expect(Kind::Id)?.to_owned()];
        while let Some(member) = self.optional(Kind::Id) {
            members.push(member.to_owned());
        }
        self.end_of_line()?;
        self.statements.alignments.push(Alignment { axis, members });
        Ok(())
    }

    /// `ID ARROW_GROUP? ':' ARROW_DIRECTION ARROW_INTO? ('--' | '-' ARCH_TITLE '-') ARROW_INTO? ARROW_DIRECTION ':' ID
    /// ARROW_GROUP? EOL`.
    fn edge(&mut self) -> Result<(), Invalid> {
        let id = self.expect(Kind::Id)?.to_owned();
        let at_group = self.optional(Kind::GroupEdge).is_some();
        self.expect(Kind::Colon)?;
        let side = self.side()?;
        let arrow = self.optional(Kind::Into).is_some();
        let from = End { id, side, arrow, at_group };
        let title = if self.optional(Kind::Line).is_some() {
            None
        } else {
            self.expect(Kind::Dash)?;
            let text = title(self.expect(Kind::Title)?);
            self.expect(Kind::Dash)?;
            Some(text)
        };
        let arrow = self.optional(Kind::Into).is_some();
        let side = self.side()?;
        self.expect(Kind::Colon)?;
        let id = self.expect(Kind::Id)?.to_owned();
        let at_group = self.optional(Kind::GroupEdge).is_some();
        self.end_of_line()?;
        self.statements.edges.push(Edge { from, to: End { id, side, arrow, at_group }, title });
        Ok(())
    }

    fn side(&mut self) -> Result<Side, Invalid> {
        let Kind::Side(side) = self.peek() else { return Err(self.unexpected()) };
        self.advance();
        Ok(side)
    }
}

/// `(name)` without its parentheses.
fn icon_name(written: &str) -> String {
    written.replace(['(', ')'], "").trim_matches(is_space).to_owned()
}

/// `[text]` without its brackets and spaces, and without its quotes when quoted, where `\"` and `\'` stand for quotes.
fn title(written: &str) -> String {
    let inside = written.strip_prefix('[').unwrap_or(written);
    let text = inside.strip_suffix(']').unwrap_or(inside).trim_matches(is_space);
    let quoted = ['"', '\''].iter().any(|&quote| text.starts_with(quote) && text.ends_with(quote));
    if !quoted {
        return text.to_owned();
    }
    text.get(1..text.len() - 1).unwrap_or_default().replace("\\\"", "\"").replace("\\'", "'").trim_matches(is_space).to_owned()
}

/// A quoted string without its quotes, each backslash escape replaced by the character it stands for.
fn unquoted(written: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::super::lexer::tokens;
    use super::*;

    fn statements(text: &str) -> Result<Statements, Invalid> {
        parse(text, &tokens(text)?)
    }

    #[test]
    fn each_kind_of_statement_is_kept_apart_in_the_order_written() {
        let read = statements("architecture-beta\n  junction j\n  service s(server)[S] in g\n  group g\n").unwrap();

        assert_eq!(read.groups, [Group { id: "g".to_owned(), icon: None, title: None, parent: None }]);
        assert_eq!((read.services[0].group.as_deref(), &read.junctions[0].kind), (Some("g"), &NodeKind::Junction));
    }

    #[test]
    fn a_service_shows_an_icon_by_its_name_or_text_unescaped() {
        let read = statements("architecture-beta\n  service a(logos:aws-s3)\n  service b \"x\\ty\\\"\"\n").unwrap();

        let icons: Vec<&NodeKind> = read.services.iter().map(|service| &service.kind).collect();
        assert_eq!(
            icons,
            [
                &NodeKind::Service { icon: Some(Icon::Named("logos:aws-s3".to_owned())), title: None },
                &NodeKind::Service { icon: Some(Icon::Text("x\ty\"".to_owned())), title: None }
            ]
        );
    }

    #[test]
    fn a_title_loses_its_brackets_spaces_and_quotes() {
        assert_eq!(title("[ My DB ]"), "My DB");
        assert_eq!(title("[\"The \\\"Main\\\" API\"]"), "The \"Main\" API");
        assert_eq!(title("['it\\'s']"), "it's");
        assert_eq!(title("[\"a\" b]"), "\"a\" b");
        assert_eq!(title("[\"]"), "");
    }

    #[test]
    fn an_edge_reads_each_end_and_its_title() {
        let read = statements("architecture-beta\n  a{group}:R <-[ x ]- L:b\n  b:T --> B:c\n").unwrap();

        let ends = |edge: &Edge| (edge.from.side, edge.from.arrow, edge.from.at_group, edge.to.side, edge.to.arrow, edge.to.at_group);
        assert_eq!(ends(&read.edges[0]), (Side::Right, true, true, Side::Left, false, false));
        assert_eq!((read.edges[0].title.as_deref(), read.edges[1].title.as_deref()), (Some("x"), None));
        assert_eq!(ends(&read.edges[1]), (Side::Top, false, false, Side::Bottom, true, false));
    }

    #[test]
    fn an_alignment_names_two_members_at_least() {
        let read = statements("architecture-beta\n  align column a b c\n").unwrap();

        assert_eq!(read.alignments, [Alignment { axis: Axis::Column, members: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()] }]);
        assert!(statements("architecture-beta\n  align row a\n").is_err());
    }

    #[test]
    fn the_first_statement_may_share_the_header_line_and_captions_take_a_line_each() {
        assert!(statements("architecture-beta service a\n").is_ok());
        assert!(statements("architecture-beta title A\n  accTitle: B\n  accDescr {\n C\n }\n").is_ok());
        assert!(statements("architecture-beta\n  service a service b\n").is_err());
    }

    #[test]
    fn the_last_title_is_the_diagram_s_and_accessibility_captions_are_none() {
        let read = statements("architecture-beta title First\n  title  Second  \n  accTitle: Not a title\n").unwrap();

        assert_eq!(read.title.as_deref(), Some("Second"));
    }

    #[test]
    fn a_statement_out_of_order_or_unfinished_is_unexpected() {
        for text in [
            "service a\n",
            "architecture-beta\n  service a \"x\"(i)\n",
            "architecture-beta\n  service a in\n",
            "architecture-beta\n  a:L - R:b\n",
        ] {
            assert!(matches!(statements(text), Err(Invalid::Unexpected { .. })), "{text:?}");
        }
    }
}
