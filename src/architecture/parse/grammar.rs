//! Mermaid's architecture grammar (`architecture.langium`), read top-down as its LL parser reads it, each value
//! converted as its value converter does.
//!
//! Each statement ends at a line end, or at the end of the text; the first may share the header's line.

use super::Invalid;
use super::db::{Alignment, Axis, Edge, End, Group, Icon, Node, NodeKind, Statements};
use super::lexer::{Kind, Side, Token};
use crate::source::cursor::Cursor;
use crate::source::is_space;
use crate::source::lexer::langium::{title_text, unquoted};

/// The statements of `tokens`, read from `text`.
pub(super) fn parse(text: &str, tokens: &[Token]) -> Result<Statements, Invalid> {
    let mut parser = Parser { cursor: Cursor::new(text, tokens), statements: Statements::default() };
    parser.diagram()?;
    Ok(parser.statements)
}

#[derive(Debug)]
struct Parser<'a> {
    cursor: Cursor<'a, Kind>,
    statements: Statements,
}

impl Parser<'_> {
    fn unexpected(&self) -> Invalid {
        self.cursor.unexpected().into()
    }

    /// `NEWLINE* 'architecture-beta' (NEWLINE | TitleAndAccessibilities | Statement)*`.
    fn diagram(&mut self) -> Result<(), Invalid> {
        self.cursor.skip_newlines();
        self.cursor.expect(Kind::Header)?;
        loop {
            match self.cursor.peek() {
                Kind::Finished => return Ok(()),
                Kind::Newline => {
                    self.cursor.advance();
                }
                Kind::Caption => {
                    if let Some(title) = title_text(self.cursor.advance()) {
                        self.statements.title = Some(title);
                    }
                    self.cursor.end_of_line()?;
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

    /// `'group' ID ARCH_ICON? ARCH_TITLE? ('in' ID)? EOL`.
    fn group(&mut self) -> Result<(), Invalid> {
        self.cursor.advance();
        let id = self.cursor.expect(Kind::Id)?.to_owned();
        let icon = self.cursor.optional(Kind::Icon).map(icon_name);
        let title = self.cursor.optional(Kind::Title).map(title);
        let parent = self.parent()?;
        self.cursor.end_of_line()?;
        self.statements.groups.push(Group { id, icon, title, parent });
        Ok(())
    }

    /// `'service' ID (STRING | ARCH_ICON)? ARCH_TITLE? ('in' ID)? EOL`.
    fn service(&mut self) -> Result<(), Invalid> {
        self.cursor.advance();
        let id = self.cursor.expect(Kind::Id)?.to_owned();
        let icon = match self.cursor.peek() {
            Kind::Str => Some(Icon::Text(unquoted(self.cursor.advance()))),
            Kind::Icon => Some(Icon::Named(icon_name(self.cursor.advance()))),
            _ => None,
        };
        let title = self.cursor.optional(Kind::Title).map(title);
        let group = self.parent()?;
        self.cursor.end_of_line()?;
        self.statements.services.push(Node { id, kind: NodeKind::Service { icon, title }, group });
        Ok(())
    }

    /// `'junction' ID ('in' ID)? EOL`.
    fn junction(&mut self) -> Result<(), Invalid> {
        self.cursor.advance();
        let id = self.cursor.expect(Kind::Id)?.to_owned();
        let group = self.parent()?;
        self.cursor.end_of_line()?;
        self.statements.junctions.push(Node { id, kind: NodeKind::Junction, group });
        Ok(())
    }

    /// `('in' ID)?`.
    fn parent(&mut self) -> Result<Option<String>, Invalid> {
        if self.cursor.optional(Kind::In).is_none() {
            return Ok(None);
        }
        Ok(Some(self.cursor.expect(Kind::Id)?.to_owned()))
    }

    /// `'align' ('row' | 'column') ID ID+ EOL`.
    fn alignment(&mut self) -> Result<(), Invalid> {
        self.cursor.advance();
        let axis = match self.cursor.peek() {
            Kind::Row => Axis::Row,
            Kind::Column => Axis::Column,
            _ => return Err(self.unexpected()),
        };
        self.cursor.advance();
        let mut members = vec![self.cursor.expect(Kind::Id)?.to_owned(), self.cursor.expect(Kind::Id)?.to_owned()];
        while let Some(member) = self.cursor.optional(Kind::Id) {
            members.push(member.to_owned());
        }
        self.cursor.end_of_line()?;
        self.statements.alignments.push(Alignment { axis, members });
        Ok(())
    }

    /// `ID ARROW_GROUP? ':' ARROW_DIRECTION ARROW_INTO? ('--' | '-' ARCH_TITLE '-') ARROW_INTO? ARROW_DIRECTION ':' ID
    /// ARROW_GROUP? EOL`.
    fn edge(&mut self) -> Result<(), Invalid> {
        let id = self.cursor.expect(Kind::Id)?.to_owned();
        let at_group = self.cursor.optional(Kind::GroupEdge).is_some();
        self.cursor.expect(Kind::Colon)?;
        let side = self.side()?;
        let arrow = self.cursor.optional(Kind::Into).is_some();
        let from = End { id, side, arrow, at_group };
        let title = if self.cursor.optional(Kind::Line).is_some() {
            None
        } else {
            self.cursor.expect(Kind::Dash)?;
            let text = title(self.cursor.expect(Kind::Title)?);
            self.cursor.expect(Kind::Dash)?;
            Some(text)
        };
        let arrow = self.cursor.optional(Kind::Into).is_some();
        let side = self.side()?;
        self.cursor.expect(Kind::Colon)?;
        let id = self.cursor.expect(Kind::Id)?.to_owned();
        let at_group = self.cursor.optional(Kind::GroupEdge).is_some();
        self.cursor.end_of_line()?;
        self.statements.edges.push(Edge { from, to: End { id, side, arrow, at_group }, title });
        Ok(())
    }

    fn side(&mut self) -> Result<Side, Invalid> {
        let Kind::Side(side) = self.cursor.peek() else { return Err(self.unexpected()) };
        self.cursor.advance();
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
    fn a_title_makes_each_run_of_two_blanks_or_more_one_space_and_keeps_a_lone_tab() {
        let read = statements("architecture-beta\n  title My  big \t diagram\tof mine\n").unwrap();

        assert_eq!(read.title.as_deref(), Some("My big diagram\tof mine"));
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
