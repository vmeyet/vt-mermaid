//! Mermaid's flowchart grammar (`flow.jison`), read top-down: each rule a method, accepting what its LALR parser
//! accepts and calling the db in the order its actions do.

use std::mem;

use super::db::{Db, Flowchart, Header, Item, LinkData, Position, Text, TextKind};
use super::lexer::{Kind, Token};
use super::prepare::Config;
use super::{Direction, Invalid, Limits, link};
use crate::error::Error;
use crate::source::cursor::Cursor;

/// Tokens a node id is made of.
const ID: [Kind; 11] = [
    Kind::Num,
    Kind::NodeString,
    Kind::Down,
    Kind::Minus,
    Kind::Default,
    Kind::Comma,
    Kind::Colon,
    Kind::Amp,
    Kind::Brkt,
    Kind::Mult,
    Kind::UnicodeText,
];
/// Tokens a label in brackets is made of.
const TEXT: [Kind; 4] = [Kind::Text, Kind::TagStart, Kind::TagEnd, Kind::UnicodeText];
/// Tokens a subgraph's header is made of.
const HEADER: [Kind; 21] = [
    Kind::Num,
    Kind::NodeString,
    Kind::Space,
    Kind::Minus,
    Kind::Amp,
    Kind::UnicodeText,
    Kind::Colon,
    Kind::Mult,
    Kind::Brkt,
    Kind::Style,
    Kind::LinkStyle,
    Kind::ClassDef,
    Kind::Class,
    Kind::Click,
    Kind::Graph,
    Kind::Dir,
    Kind::Subgraph,
    Kind::End,
    Kind::Down,
    Kind::Up,
    Kind::StartLink,
];
/// Tokens a style is made of.
const STYLE: [Kind; 6] = [Kind::Num, Kind::NodeString, Kind::Colon, Kind::Space, Kind::Brkt, Kind::Style];
/// Tokens a click's callback name is made of.
const ALPHA_NUM: [Kind; 11] = [
    Kind::Num,
    Kind::UnicodeText,
    Kind::NodeString,
    Kind::Dir,
    Kind::Down,
    Kind::Minus,
    Kind::Comma,
    Kind::Colon,
    Kind::Amp,
    Kind::Brkt,
    Kind::Mult,
];
const LINKS: [Kind; 3] = [Kind::Link, Kind::StartLink, Kind::LinkId];

/// A bracket shape: the tokens before the label, then each closing and mermaid's name for the shape it makes.
#[derive(Debug)]
struct Bracket {
    opening: &'static [Kind],
    closings: &'static [(&'static [Kind], &'static str)],
}

const BRACKETS: [Bracket; 13] = [
    Bracket { opening: &[Kind::Sqs], closings: &[(&[Kind::Sqe], "square")] },
    Bracket { opening: &[Kind::DoubleCircleStart], closings: &[(&[Kind::DoubleCircleEnd], "doublecircle")] },
    Bracket { opening: &[Kind::Ps, Kind::Ps], closings: &[(&[Kind::Pe, Kind::Pe], "circle")] },
    Bracket { opening: &[Kind::EllipseStart], closings: &[(&[Kind::EllipseEnd], "ellipse")] },
    Bracket { opening: &[Kind::StadiumStart], closings: &[(&[Kind::StadiumEnd], "stadium")] },
    Bracket { opening: &[Kind::SubroutineStart], closings: &[(&[Kind::SubroutineEnd], "subroutine")] },
    Bracket { opening: &[Kind::CylinderStart], closings: &[(&[Kind::CylinderEnd], "cylinder")] },
    Bracket { opening: &[Kind::Ps], closings: &[(&[Kind::Pe], "round")] },
    Bracket { opening: &[Kind::DiamondStart, Kind::DiamondStart], closings: &[(&[Kind::DiamondStop, Kind::DiamondStop], "hexagon")] },
    Bracket { opening: &[Kind::DiamondStart], closings: &[(&[Kind::DiamondStop], "diamond")] },
    Bracket { opening: &[Kind::TagEnd], closings: &[(&[Kind::Sqe], "odd")] },
    Bracket { opening: &[Kind::TrapStart], closings: &[(&[Kind::TrapEnd], "trapezoid"), (&[Kind::InvTrapEnd], "lean_right")] },
    Bracket { opening: &[Kind::InvTrapStart], closings: &[(&[Kind::InvTrapEnd], "inv_trapezoid"), (&[Kind::TrapEnd], "lean_left")] },
];

/// Reads `tokens` of `text` into the db.
pub(super) fn parse(text: &str, tokens: &[Token], limits: Limits, config: Config) -> Result<Flowchart, Error> {
    let mut parser = Parser { cursor: Cursor::new(text, tokens), db: Db::new(limits, config), opened: 0 };
    parser.header()?;
    parser.document()?;
    parser.db.check_places()?;
    Ok(parser.db.into_flowchart())
}

#[derive(Debug)]
struct Parser<'a> {
    cursor: Cursor<'a, Kind>,
    db: Db,
    opened: usize,
}

/// A subgraph being read: its header and the items of the body around it.
#[derive(Debug)]
struct Open {
    header: Header,
    outer: Vec<Item>,
}

impl<'a> Parser<'a> {
    /// Whether the tokens at hand are `kinds`.
    fn ahead(&self, kinds: &[Kind]) -> bool {
        kinds.iter().enumerate().all(|(ahead, &kind)| self.cursor.peek_at(ahead) == kind)
    }

    fn unexpected(&self) -> Error {
        self.cursor.unexpected().into()
    }

    /// The text of the tokens of `kinds` at hand, at least one.
    fn joined(&mut self, kinds: &[Kind]) -> Result<String, Error> {
        if !kinds.contains(&self.cursor.peek()) {
            return Err(self.unexpected());
        }
        let mut joined = String::new();
        while kinds.contains(&self.cursor.peek()) {
            joined.push_str(self.cursor.advance());
        }
        Ok(joined)
    }

    fn spaces(&mut self) -> bool {
        let spaced = self.cursor.peek() == Kind::Space;
        while self.cursor.peek() == Kind::Space {
            self.cursor.advance();
        }
        spaced
    }

    /// `graphConfig`: the header and its direction, or a line end without one.
    fn header(&mut self) -> Result<(), Error> {
        while matches!(self.cursor.peek(), Kind::Space | Kind::Newline) {
            self.cursor.advance();
        }
        self.cursor.expect(Kind::Graph)?;
        if self.cursor.peek() == Kind::NoDir {
            self.cursor.advance();
            return Ok(());
        }
        let direction = header_direction(self.cursor.expect(Kind::Dir)?);
        self.db.set_direction(direction);
        match self.cursor.peek() {
            Kind::Semi | Kind::Newline => {
                self.cursor.advance();
                Ok(())
            }
            Kind::Space => {
                self.spaces();
                self.cursor.expect(Kind::Newline)?;
                Ok(())
            }
            _ => Err(self.unexpected()),
        }
    }

    /// `document`: statements up to the end, a subgraph's body up to its `end`.
    fn document(&mut self) -> Result<(), Error> {
        let mut open: Vec<Open> = Vec::new();
        let mut items: Vec<Item> = Vec::new();
        loop {
            match self.cursor.peek() {
                Kind::Eof if open.is_empty() => return Ok(()),
                Kind::End if !open.is_empty() => {
                    self.cursor.advance();
                    let Some(subgraph) = open.pop() else { continue };
                    let id = self.db.add_subgraph(subgraph.header, mem::replace(&mut items, subgraph.outer))?;
                    items.push(Item::Name(id));
                }
                Kind::Subgraph => {
                    let header = self.subgraph_header()?;
                    self.db.check_subgraph()?;
                    open.push(Open { header, outer: mem::take(&mut items) });
                }
                Kind::Newline | Kind::Space | Kind::Semi => {
                    let name = self.cursor.advance().to_owned();
                    items.push(Item::Name(name));
                }
                Kind::AccTitle | Kind::AccDescr => {
                    self.cursor.advance();
                    let value = self.joined(&[Kind::AccTitleValue, Kind::AccDescrValue])?;
                    items.push(Item::Name(value.trim_matches(super::is_space).to_owned()));
                }
                Kind::AccDescrMultilineValue => {
                    let value = self.cursor.advance().trim_matches(super::is_space).to_owned();
                    items.push(Item::Name(value));
                }
                Kind::Direction(direction) => {
                    self.cursor.advance();
                    items.push(Item::Direction(direction));
                }
                Kind::Style | Kind::LinkStyle | Kind::ClassDef | Kind::Class | Kind::Click => {
                    self.styling()?;
                    self.separator()?;
                }
                _ => {
                    let nodes = self.vertex_statement()?;
                    self.separator()?;
                    items.push(Item::Nodes(nodes));
                }
            }
        }
    }

    /// A line end or `;` ends a statement, and so does the end of the text, left for the document to read.
    fn separator(&mut self) -> Result<(), Error> {
        match self.cursor.peek() {
            Kind::Newline | Kind::Semi => {
                self.cursor.advance();
                Ok(())
            }
            Kind::Eof => Ok(()),
            _ => Err(self.unexpected()),
        }
    }

    /// `subgraph id`, `subgraph id[title]` or `subgraph "title"`, then a separator; mermaid fails on a bare
    /// `subgraph` once it reaches its `end`.
    fn subgraph_header(&mut self) -> Result<Header, Error> {
        self.cursor.advance();
        let opened = self.opened;
        self.opened += 1;
        if self.cursor.peek() != Kind::Space {
            self.separator()?;
            return Err(Invalid::UntitledSubgraph.into());
        }
        self.cursor.advance();
        let id = match self.cursor.peek() {
            Kind::Str => Text { value: self.cursor.advance().to_owned(), kind: TextKind::Text },
            Kind::MdStr => Text { value: self.cursor.advance().to_owned(), kind: TextKind::Markdown },
            _ => Text { value: self.joined(&HEADER)?, kind: TextKind::Text },
        };
        let title = if self.cursor.peek() == Kind::Sqs {
            self.cursor.advance();
            let title = self.text()?;
            self.cursor.expect(Kind::Sqe)?;
            Some(title)
        } else {
            None
        };
        self.separator()?;
        Ok(Header { id, title, opened })
    }

    /// `vertexStatement`: nodes joined by links; its nodes listed the way mermaid lists them, the last group first.
    fn vertex_statement(&mut self) -> Result<Vec<String>, Error> {
        let mut group = self.node()?;
        self.trailing_shape_data(&group)?;
        self.spaces();
        let mut nodes = group.clone();
        while LINKS.contains(&self.cursor.peek()) {
            let link = self.link()?;
            let next = self.node()?;
            self.trailing_shape_data(&next)?;
            self.db.add_link(&group, &next, &link)?;
            self.spaces();
            nodes = next.iter().cloned().chain(nodes).collect();
            group = next;
        }
        Ok(nodes)
    }

    /// `node`: vertices joined by ` & `, a block before the `&` going to the vertex before it.
    fn node(&mut self) -> Result<Vec<String>, Error> {
        let mut nodes = vec![self.styled_vertex()?];
        loop {
            let mark = self.cursor;
            let block = self.block_of_node();
            if !(self.spaces() && self.cursor.peek() == Kind::Amp) {
                self.cursor = mark;
                return Ok(nodes);
            }
            self.cursor.advance();
            if !self.spaces() {
                return Err(self.unexpected());
            }
            let next = self.styled_vertex()?;
            if let (Some(block), Some(last)) = (block, nodes.last()) {
                self.db.add_vertex(last, None, None, Some(&block))?;
            }
            nodes.push(next);
        }
    }

    fn trailing_shape_data(&mut self, nodes: &[String]) -> Result<(), Error> {
        match (self.block_of_node(), nodes.last()) {
            (Some(block), Some(last)) => self.db.add_vertex(last, None, None, Some(&block)),
            _ => Ok(()),
        }
    }

    /// `withShape`: the block after a node, blanks on the same line before it or not.
    fn block_of_node(&mut self) -> Option<String> {
        if self.ahead(&[Kind::Space, Kind::ShapeData]) {
            self.cursor.advance();
        }
        self.shape_data()
    }

    /// `shapeData`: the text of a block, quotes kept, line ends inside quotes as `<br/>`.
    fn shape_data(&mut self) -> Option<String> {
        let mut block: Option<String> = None;
        loop {
            match self.cursor.peek() {
                Kind::ShapeData => {
                    let part = self.cursor.advance();
                    let part = if part == "@{" { "" } else { part }.to_owned();
                    block.get_or_insert_default().push_str(&part);
                }
                Kind::ShapeDataString => {
                    let part = self.cursor.advance().to_owned();
                    block.get_or_insert_default().push_str(&with_line_breaks(&part));
                }
                _ => return block,
            }
        }
    }

    /// `styledVertex`: a vertex and the class after `:::`.
    fn styled_vertex(&mut self) -> Result<String, Error> {
        let id = self.vertex()?;
        if self.cursor.peek() == Kind::StyleSeparator {
            self.cursor.advance();
            let class = self.joined(&ID)?;
            self.db.set_class(&id, &class)?;
        }
        Ok(id)
    }

    /// `vertex`: an id and the label in the brackets of its shape.
    fn vertex(&mut self) -> Result<String, Error> {
        let id = self.joined(&ID)?;
        if self.cursor.peek() == Kind::VertexWithPropsStart {
            self.cursor.advance();
            self.cursor.expect(Kind::NodeString)?;
            self.cursor.expect(Kind::Colon)?;
            self.cursor.expect(Kind::NodeString)?;
            self.cursor.expect(Kind::Pipe)?;
            let text = self.text()?;
            self.cursor.expect(Kind::Sqe)?;
            self.db.add_vertex(&id, Some(text), Some("rect"), None)?;
            return Ok(id);
        }
        let Some(bracket) = BRACKETS.iter().find(|bracket| self.ahead(bracket.opening)) else {
            self.db.add_vertex(&id, None, None, None)?;
            return Ok(id);
        };
        self.cursor.advance_by(bracket.opening.len());
        let text = self.text()?;
        let &(closing, name) = bracket.closings.iter().find(|(closing, _)| self.ahead(closing)).ok_or_else(|| self.unexpected())?;
        self.cursor.advance_by(closing.len());
        self.db.add_vertex(&id, Some(text), Some(name), None)?;
        Ok(id)
    }

    /// `text`: one quoted or Markdown string, or plain text.
    fn text(&mut self) -> Result<Text, Error> {
        match self.cursor.peek() {
            Kind::Str => Ok(Text { value: self.cursor.advance().to_owned(), kind: TextKind::String }),
            Kind::MdStr => Ok(Text { value: self.cursor.advance().to_owned(), kind: TextKind::Markdown }),
            _ => Ok(Text { value: self.joined(&TEXT)?, kind: TextKind::Text }),
        }
    }

    /// `link`: an optional id, then the link with its text in pipes after it or in its middle.
    fn link(&mut self) -> Result<LinkData, Error> {
        let id = if self.cursor.peek() == Kind::LinkId { Some(self.cursor.advance().replacen('@', "", 1)) } else { None };
        if self.cursor.peek() == Kind::StartLink {
            let start = self.cursor.advance().to_owned();
            let text = match self.cursor.peek() {
                Kind::Str => Text { value: self.cursor.advance().to_owned(), kind: TextKind::String },
                Kind::MdStr => Text { value: self.cursor.advance().to_owned(), kind: TextKind::Markdown },
                _ => Text { value: self.joined(&[Kind::EdgeText, Kind::UnicodeText])?, kind: TextKind::Text },
            };
            let end = self.cursor.expect(Kind::Link)?;
            return Ok(LinkData { link: link::read(end, Some(&start)), text: Some(text), id });
        }
        let end = self.cursor.expect(Kind::Link)?;
        let link = link::read(end, None);
        let text = if self.cursor.peek() == Kind::Pipe {
            self.cursor.advance();
            let text = self.text()?;
            self.cursor.expect(Kind::Pipe)?;
            self.spaces();
            Some(text)
        } else {
            None
        };
        Ok(LinkData { link, text, id })
    }

    /// `style`, `classDef`, `class`, `linkStyle` and `click` statements.
    fn styling(&mut self) -> Result<(), Error> {
        let keyword = self.cursor.peek();
        let written = self.cursor.advance();
        if keyword == Kind::Click {
            return self.click(written);
        }
        self.cursor.expect(Kind::Space)?;
        if keyword == Kind::LinkStyle {
            return self.link_style();
        }
        let id = self.joined(&ID)?;
        self.cursor.expect(Kind::Space)?;
        match keyword {
            Kind::Style => {
                let styles = self.styles()?;
                self.db.add_styles(&id, styles)
            }
            Kind::ClassDef => {
                let styles = self.styles()?;
                self.db.add_class(&id, styles)
            }
            _ => {
                let class = self.joined(&ID)?;
                self.db.set_class(&id, &class)
            }
        }
    }

    /// `linkStyle default|0,1 [interpolate curve] styles`.
    fn link_style(&mut self) -> Result<(), Error> {
        let positions = if self.cursor.peek() == Kind::Default {
            self.cursor.advance();
            vec![Position::Default]
        } else {
            let mut positions = vec![Position::Index(self.cursor.expect(Kind::Num)?.to_owned())];
            while self.cursor.peek() == Kind::Comma {
                self.cursor.advance();
                positions.push(Position::Index(self.cursor.expect(Kind::Num)?.to_owned()));
            }
            positions
        };
        self.cursor.expect(Kind::Space)?;
        if self.cursor.peek() == Kind::Interpolate {
            self.cursor.advance();
            self.cursor.expect(Kind::Space)?;
            self.joined(&ALPHA_NUM)?;
            self.db.interpolate_links(&positions)?;
            if self.cursor.peek() != Kind::Space {
                return Ok(());
            }
            self.cursor.advance();
        }
        let styles = self.styles()?;
        self.db.style_links(&positions, styles)
    }

    /// `stylesOpt`: styles separated by commas, as the text they are written in.
    fn styles(&mut self) -> Result<&'a str, Error> {
        let mark = self.cursor;
        self.skip(&STYLE)?;
        while self.cursor.peek() == Kind::Comma {
            self.cursor.advance();
            self.skip(&STYLE)?;
        }
        Ok(self.cursor.since(mark))
    }

    /// Reads past the tokens of `kinds` at hand, at least one, as [`Self::joined`] does without keeping their text.
    fn skip(&mut self, kinds: &[Kind]) -> Result<(), Error> {
        if !kinds.contains(&self.cursor.peek()) {
            return Err(self.unexpected());
        }
        while kinds.contains(&self.cursor.peek()) {
            self.cursor.advance();
        }
        Ok(())
    }

    /// `click ids`, then a callback, a link or a function name, each with an optional tooltip and target: only a link
    /// counts, as mermaid runs no callback at its default security level.
    fn click(&mut self, ids: &str) -> Result<(), Error> {
        match self.cursor.peek() {
            Kind::CallbackName => {
                self.cursor.advance();
                if self.cursor.peek() == Kind::CallbackArgs {
                    self.cursor.advance();
                }
                self.optional_pair(Kind::Str);
            }
            Kind::Href | Kind::Str => {
                if self.cursor.peek() == Kind::Href {
                    self.cursor.advance();
                }
                let url = self.cursor.expect(Kind::Str)?;
                self.optional_pair(Kind::Str);
                self.optional_pair(Kind::LinkTarget);
                self.db.set_url(ids, url)?;
            }
            _ => {
                self.joined(&ALPHA_NUM)?;
                self.optional_pair(Kind::Str);
            }
        }
        Ok(())
    }

    /// A space and a token of `kind`, read only when both are there.
    fn optional_pair(&mut self, kind: Kind) {
        if self.cursor.peek() == Kind::Space && self.cursor.peek_at(1) == kind {
            self.cursor.advance_by(2);
        }
    }
}

/// `setDirection`: arrows name directions, `TD` is `TB`.
fn header_direction(written: &str) -> Direction {
    match written.trim_matches(super::is_space) {
        "<" | "RL" => Direction::RL,
        "^" | "BT" => Direction::BT,
        ">" | "LR" => Direction::LR,
        _ => Direction::TB,
    }
}

/// Mermaid's lexer turns a line end and the spaces after it, inside a block's quotes, into `<br/>`.
fn with_line_breaks(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(line_end) = rest.find('\n') {
        out.push_str(&rest[..line_end]);
        out.push_str("<br/>");
        rest = rest[line_end + 1..].trim_start_matches(super::is_space);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::super::{Limits, parse};
    use super::*;
    use crate::error::MAX_STYLED_IDS;

    const LIMITS: Limits = Limits { bytes: usize::MAX, nodes: 100, edges: 100 };

    fn read(source: &str) -> Flowchart {
        parse(source, LIMITS).unwrap()
    }

    fn edges(flowchart: &Flowchart) -> Vec<(&str, &str, &str)> {
        flowchart.edges.iter().map(|edge| (edge.start.as_str(), edge.end.as_str(), edge.text.value.as_str())).collect()
    }

    #[test]
    fn a_header_names_the_direction_and_arrows_name_it_too() {
        let direction = |source: &str| read(source).direction;

        assert_eq!(
            [direction("flowchart\nA"), direction("graph RL;A"), direction("graph >\nA"), direction("graph TD\nA")],
            [Direction::TB, Direction::RL, Direction::LR, Direction::TB]
        );
    }

    #[test]
    fn a_chain_links_each_group_of_nodes_to_the_next() {
        let flowchart = read("graph TD\n  A & B -->|go| C -- stop --> D\n");

        assert_eq!(edges(&flowchart), [("A", "C", "go"), ("B", "C", "go"), ("C", "D", "stop")]);
    }

    #[test]
    fn a_block_before_an_ampersand_belongs_to_the_node_before_it() {
        let flowchart = read("graph TD\n  A@{ shape: hex } & B --> C@{ shape: cyl }\n");

        let shapes: Vec<Option<&str>> = flowchart.nodes.iter().map(|node| node.shape.as_deref()).collect();
        assert_eq!(shapes, [Some("hex"), None, Some("cyl")]);
    }

    #[test]
    fn blanks_on_the_same_line_may_stand_before_a_block() {
        let source = "graph TD\n  A @{ shape: hex } & B[b] \t @{ shape: rounded } --> C  @{ shape: cyl } --> D @{ shape: diam }\n";

        let flowchart = read(source);

        let shapes: Vec<Option<&str>> = flowchart.nodes.iter().map(|node| node.shape.as_deref()).collect();
        assert_eq!(shapes, [Some("hex"), Some("rounded"), Some("cyl"), Some("diam")]);
        assert_eq!(flowchart.edges.len(), 3);
    }

    #[test]
    fn a_subgraph_lists_each_statements_nodes_the_last_group_first() {
        let flowchart = read("graph TD\n  subgraph one [The one]\n    direction LR\n    A --> B --> C\n    D\n  end\n");

        let subgraph = &flowchart.subgraphs[0];
        assert_eq!((subgraph.id.as_str(), subgraph.title.value.as_str(), subgraph.direction), ("one", "The one", Some(Direction::LR)));
        assert_eq!(subgraph.nodes, ["C", "B", "A", "D"]);
    }

    #[test]
    fn statements_that_style_nodes_are_read() {
        let source = "graph TD\n  A --> B\n  classDef hot fill:#f00,stroke-width:2px\n  class A hot\n  style B fill:#0f0\n  linkStyle 0 stroke:red\n  click A callback \"tip\"\n";

        assert_eq!(read(source).nodes.len(), 2);
    }

    fn links(flowchart: &Flowchart) -> Vec<(&str, Option<&str>)> {
        flowchart.nodes.iter().map(|node| (node.id.as_str(), node.url.as_ref().map(crate::source::url::Url::as_str))).collect()
    }

    #[test]
    fn a_click_links_each_node_it_lists_to_its_url_in_every_link_form() {
        let source = "graph TD\n  A & B & C & D & E\n  click A \"https://a.example\"\n  click B href \"https://b.example\" \"tip\"\n  click C \"https://c.example\" _blank\n  click D,E href \"https://d.example\" \"tip\" _self\n";

        let expected = [
            ("A", Some("https://a.example")),
            ("B", Some("https://b.example")),
            ("C", Some("https://c.example")),
            ("D", Some("https://d.example")),
            ("E", Some("https://d.example")),
        ];
        assert_eq!(links(&read(source)), expected);
    }

    #[test]
    fn a_click_running_a_callback_links_nothing() {
        let source = "graph TD\n  A & B & C\n  click A callback\n  click B call back(1, \"x\") \"tip\"\n  click C back \"tip\"\n";

        assert_eq!(links(&read(source)), [("A", None), ("B", None), ("C", None)]);
    }

    #[test]
    fn a_click_before_its_node_or_naming_none_links_nothing() {
        let source = "graph TD\n  click A \"https://a.example\"\n  A\n  click Z \"https://z.example\"\n";

        assert_eq!(links(&read(source)), [("A", None)]);
    }

    #[test]
    fn a_later_click_replaces_the_link_and_one_mermaid_blanks_removes_it() {
        let source = "graph TD\n  A & B\n  click A \"https://a.example\"\n  click A \"https://new.example\"\n  click B \"https://b.example\"\n  click B \"javascript:alert(1)\"\n";

        assert_eq!(links(&read(source)), [("A", Some("https://new.example")), ("B", None)]);
    }

    #[test]
    fn a_click_url_reads_its_entities() {
        let source = "graph TD\n  A\n  click A \"https://a.example/?x=1&amp;y=2#35;z\"\n";

        assert_eq!(links(&read(source)), [("A", Some("https://a.example/?x=1&y=2#z"))]);
    }

    #[test]
    fn a_statements_styles_are_read_as_written_spaces_included() {
        let flowchart = read("graph TD\n  A --> B\n  style A fill: #f00 ,stroke-width: 4px\n");

        assert_eq!(flowchart.nodes[0].own, crate::style::Declarations::read("fill:#f00;stroke-width:4px").unwrap());
    }

    #[test]
    fn a_link_style_listing_ids_up_to_the_limit_is_read_and_one_more_refused() {
        let source = |count: usize| format!("graph TD\n  A --> B\n  linkStyle {} stroke:#0f0\n", vec!["0"; count].join(","));

        assert!(parse(&source(MAX_STYLED_IDS), LIMITS).is_ok());
        assert_eq!(parse(&source(MAX_STYLED_IDS + 1), LIMITS), Err(Error::TooManyStyledIds { ids: MAX_STYLED_IDS + 1 }));
    }

    #[test]
    fn what_mermaid_refuses_is_refused() {
        let refused = [
            "graph TD\n  end\n",
            "graph TD\n  subgraph one\n  A\n",
            "graph TD\n  subgraph\n  A\n  end\n",
            "graph TD\n  A[ \"a\" ]\n",
            "graph TD A-->B\n",
            "graph TD\n  A\n  @{ shape: hex }\n",
            "graph TD\n  A @{ shape: hex } @{ label: two }\n",
        ];

        for source in refused {
            assert!(matches!(parse(source, LIMITS), Err(Error::Invalid { .. })), "{source:?}");
        }
    }
}
