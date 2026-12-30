//! Mermaid's block db (`blockDB.ts`): what `populateBlockDatabase` makes of the statements, once the whole source
//! parsed.

use std::collections::HashMap;

use super::lexer::Direction;
use super::{Invalid, Limits};
use crate::error::Error;
use crate::source::is_space;
use crate::style::{self, Classes, Declarations, Style, Styling};

/// A block diagram as mermaid's db holds it once the source is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::block) struct BlockDiagram {
    /// Columns of the grid the blocks fill, row after row; none fits them all on one row.
    pub(in crate::block) columns: Option<usize>,
    /// The blocks the diagram holds, in the order the source first names them.
    pub(in crate::block) blocks: Vec<Block>,
    pub(in crate::block) edges: Vec<Edge>,
    pub(super) classes: Classes,
}

impl BlockDiagram {
    /// The style of `block`: each class it is given in turn, or `classDef default` when it is given none, then its own
    /// `style`.
    pub(in crate::block) fn style(&self, block: &Block) -> Style {
        let Styling { classes, own } = &block.styling;
        if classes.is_empty() { self.classes.style([""; 0], *own) } else { self.classes.style_without_default(classes, *own) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::block) struct Block {
    /// As written, or `id-<n>` for a composite without a name and a space, counted in the order they are read.
    pub(in crate::block) id: String,
    pub(in crate::block) label: String,
    pub(in crate::block) shape: Shape,
    /// Columns of the grid it spans.
    pub(in crate::block) width: usize,
    /// A composite's columns; none fits its blocks on one row.
    pub(in crate::block) columns: Option<usize>,
    /// Where a block arrow points.
    pub(in crate::block) directions: Vec<Direction>,
    /// A composite's blocks.
    pub(in crate::block) children: Vec<Block>,
    pub(super) styling: Styling,
}

/// A block's `type` in mermaid's db.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::block) enum Shape {
    /// A block without a shape, `na`.
    Plain,
    Square,
    Round,
    Circle,
    RectLeftInvArrow,
    Diamond,
    Hexagon,
    Stadium,
    Subroutine,
    Cylinder,
    DoubleCircle,
    LeanRight,
    LeanLeft,
    Trapezoid,
    InvTrapezoid,
    BlockArrow,
    /// A block holding blocks.
    Composite,
    /// A column left empty.
    Space,
}

/// What `typeStr2Type` makes of a shape's opening and closing, written together.
const SHAPES: [(&str, Shape); 15] = [
    ("[]", Shape::Square),
    ("()", Shape::Round),
    ("(())", Shape::Circle),
    (">]", Shape::RectLeftInvArrow),
    ("{}", Shape::Diamond),
    ("{{}}", Shape::Hexagon),
    ("([])", Shape::Stadium),
    ("[[]]", Shape::Subroutine),
    ("[()]", Shape::Cylinder),
    ("((()))", Shape::DoubleCircle),
    ("[//]", Shape::LeanRight),
    ("[\\\\]", Shape::LeanLeft),
    ("[/\\]", Shape::Trapezoid),
    ("[\\/]", Shape::InvTrapezoid),
    ("<[]>", Shape::BlockArrow),
];

impl Shape {
    /// The shape a block's opening and closing, written together, give; any pair mermaid does not name is plain.
    pub(super) fn of(opening: &str, closing: &str) -> Self {
        let named =
            |written: &str| written.len() == opening.len() + closing.len() && written.starts_with(opening) && written.ends_with(closing);
        SHAPES.iter().find(|(written, _)| named(written)).map_or(Self::Plain, |&(_, shape)| shape)
    }
}

/// An edge from the block `from` to the block `to`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::block) struct Edge {
    pub(in crate::block) from: String,
    pub(in crate::block) to: String,
    pub(in crate::block) label: String,
    pub(in crate::block) arrow: Arrow,
}

/// An edge's line and heads, as mermaid reads them from the line's last part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::block) struct Arrow {
    pub(in crate::block) start: Option<Head>,
    pub(in crate::block) end: Option<Head>,
    pub(in crate::block) stroke: Stroke,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::block) enum Head {
    Point,
    Cross,
    Circle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::block) enum Stroke {
    Normal,
    Thick,
    Dotted,
}

impl Arrow {
    /// `edgeStrToEdgeStartData`, `edgeStrToEdgeData`, `edgeStrToThickness` and `edgeStrToPattern` on `line`.
    pub(super) fn of(line: &str) -> Self {
        let trimmed = line.trim_matches(is_space);
        let head = |char: Option<char>, point: char| match char {
            Some('x') => Some(Head::Cross),
            Some('o') => Some(Head::Circle),
            Some(char) if char == point => Some(Head::Point),
            _ => None,
        };
        let stroke = if line.contains("==") {
            Stroke::Thick
        } else if line.contains(".-") {
            Stroke::Dotted
        } else {
            Stroke::Normal
        };
        Self { start: head(trimmed.chars().next(), '<'), end: head(trimmed.chars().next_back(), '>'), stroke }
    }
}

/// A block as a statement names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Node {
    pub(super) id: String,
    pub(super) label: Option<String>,
    pub(super) shape: Shape,
    pub(super) directions: Vec<Direction>,
    pub(super) width: usize,
}

impl Node {
    pub(super) fn named(id: &str) -> Self {
        Self { id: id.to_owned(), label: None, shape: Shape::Plain, directions: Vec::new(), width: 1 }
    }
}

/// What the grammar hands the db, flattened in the order mermaid's db walks it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Block(Node),
    Edge {
        from: Node,
        to: Node,
        label: String,
        arrow: Arrow,
    },
    Space(usize),
    Columns(Option<usize>),
    /// A composite opens: named by its header, or not.
    Open(Option<Node>),
    Close,
    ClassDef {
        class: String,
        css: String,
    },
    /// `class`: the ids it names, as written, and the class it gives them.
    Class {
        ids: String,
        class: String,
    },
    /// `style`: the ids it names, as written, and what it sets.
    Style {
        ids: String,
        css: String,
    },
}

/// Applies `statements` in order, as `setHierarchy` does once the whole source parsed.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<BlockDiagram, Error> {
    let root = Entry::of(Node::named("root"), String::new());
    let mut db = Db {
        limits,
        entries: vec![root],
        index: HashMap::new(),
        open: vec![Open { entry: 0, added: false }],
        edges: Vec::new(),
        classes: Classes::default(),
        blocks: 0,
        generated: 0,
    };
    for statement in statements {
        db.apply(statement)?;
    }
    Ok(db.finished())
}

/// A block mermaid's db made, holding its children by their place among the entries.
#[derive(Debug, Clone)]
struct Entry {
    block: Block,
    children: Vec<usize>,
}

impl Entry {
    fn of(node: Node, label: String) -> Self {
        let Node { id, shape, directions, width, .. } = node;
        Self {
            block: Block { id, label, shape, width, columns: None, directions, children: Vec::new(), styling: Styling::default() },
            children: Vec::new(),
        }
    }
}

/// A composite open around the statement being applied.
#[derive(Debug, Clone, Copy)]
struct Open {
    entry: usize,
    /// Whether it is new, so goes into its parent once closed; one named like a block before only changes that block.
    added: bool,
}

#[derive(Debug)]
struct Db {
    limits: Limits,
    /// Every block the db holds, the root first, and the composites never shown: each one after the composite holding it.
    entries: Vec<Entry>,
    /// The entry each id names: the first one made with it.
    index: HashMap<String, usize>,
    open: Vec<Open>,
    edges: Vec<Edge>,
    classes: Classes,
    /// Blocks counted towards the limit.
    blocks: usize,
    /// Ids made for composites without a name and for spaces.
    generated: usize,
}

impl Db {
    fn apply(&mut self, statement: Statement) -> Result<(), Error> {
        match statement {
            Statement::Block(node) => self.add_to_parent(node),
            Statement::Edge { from, to, label, arrow } => {
                let edge = Edge { from: from.id.clone(), to: to.id.clone(), label, arrow };
                self.add_to_parent(from)?;
                self.edges.push(edge);
                if self.edges.len() > self.limits.edges {
                    return Err(Error::TooManyEdges { edges: self.edges.len() });
                }
                self.add_to_parent(to)
            }
            Statement::Space(columns) => self.add_spaces(columns),
            Statement::Columns(columns) => {
                self.check_columns(columns.unwrap_or(0))?;
                let parent = self.parent();
                self.entries[parent].block.columns = columns;
                Ok(())
            }
            Statement::Open(header) => {
                let node = header.unwrap_or_else(|| Node::named(&self.generated_id()));
                let open = match self.add(Node { shape: Shape::Composite, ..node })? {
                    Some(entry) => Open { entry, added: true },
                    None => Open { entry: self.detached(), added: false },
                };
                self.open.push(open);
                Ok(())
            }
            Statement::Close => {
                if let Some(Open { entry, added: true }) = self.open.pop() {
                    self.adopt(entry);
                }
                Ok(())
            }
            Statement::ClassDef { class, css } => self.classes.define(&class, Declarations::read(&css)?),
            Statement::Class { ids, class } => self.add_classed(&ids, &class),
            Statement::Style { css, .. } if css.is_empty() => Ok(()),
            Statement::Style { ids, css } => self.restyle(ids, &css),
        }
    }

    fn parent(&self) -> usize {
        self.open.last().map_or(0, |open| open.entry)
    }

    /// An entry no id names, holding the blocks of a composite named like a block before: made, but never shown.
    fn detached(&mut self) -> usize {
        self.entries.push(Entry::of(Node::named(""), String::new()));
        self.entries.len() - 1
    }

    fn adopt(&mut self, child: usize) {
        let parent = self.parent();
        self.entries[parent].children.push(child);
    }

    fn add_to_parent(&mut self, node: Node) -> Result<(), Error> {
        if let Some(entry) = self.add(node)? {
            self.adopt(entry);
        }
        Ok(())
    }

    /// The entry `node` makes when its id is new; a block named before takes its shape unless plain, and its label
    /// unless that is its id.
    fn add(&mut self, node: Node) -> Result<Option<usize>, Error> {
        self.check_columns(node.width)?;
        let label = match node.label.as_deref() {
            Some(label) if !label.is_empty() => label.to_owned(),
            _ if node.shape == Shape::Composite => String::new(),
            _ => node.id.clone(),
        };
        let Some(&first) = self.index.get(&node.id) else {
            let entry = self.entries.len();
            self.index.insert(node.id.clone(), entry);
            self.entries.push(Entry::of(node, label));
            self.count(1)?;
            return Ok(Some(entry));
        };
        let block = &mut self.entries[first].block;
        if node.shape != Shape::Plain {
            block.shape = node.shape;
        }
        if label != node.id {
            block.label = label;
        }
        Ok(None)
    }

    /// `space:<n>`: n blocks, each one column, named after the space's id and their place.
    fn add_spaces(&mut self, columns: usize) -> Result<(), Error> {
        self.count(columns)?;
        let id = self.generated_id();
        for place in 0..columns {
            let space = Node { shape: Shape::Space, ..Node::named(&format!("{id}-{place}")) };
            let entry = self.entries.len();
            self.index.insert(space.id.clone(), entry);
            self.entries.push(Entry::of(space, id.clone()));
            self.adopt(entry);
        }
        Ok(())
    }

    /// `setCssClass`: an id not named before makes a block outside the hierarchy, so a block named after it never
    /// shows; an id after a comma is looked up with its spaces and made without them.
    fn add_classed(&mut self, ids: &str, class: &str) -> Result<(), Error> {
        for written in style::split_styled_ids(ids)? {
            let entry = match self.index.get(written) {
                Some(&entry) => entry,
                None => self.hidden(written.trim_matches(is_space))?,
            };
            self.entries[entry].block.styling.give(&[class])?;
        }
        Ok(())
    }

    /// A new block named `id`, outside the hierarchy.
    fn hidden(&mut self, id: &str) -> Result<usize, Error> {
        let entry = self.entries.len();
        self.index.insert(id.to_owned(), entry);
        self.entries.push(Entry::of(Node::named(id), id.to_owned()));
        self.count(1)?;
        Ok(entry)
    }

    /// `addStyle2Node`: what an earlier `style` of the same block set is dropped.
    fn restyle(&mut self, id: String, css: &str) -> Result<(), Error> {
        let declarations = Declarations::read(css)?;
        let Some(&entry) = self.index.get(&id) else { return Err(Invalid::Unstyled { id }.into()) };
        self.entries[entry].block.styling.own = declarations;
        Ok(())
    }

    fn generated_id(&mut self) -> String {
        self.generated += 1;
        format!("id-{}", self.generated)
    }

    fn count(&mut self, blocks: usize) -> Result<(), Error> {
        self.blocks = self.blocks.saturating_add(blocks);
        if self.blocks > self.limits.nodes { Err(Error::TooManyNodes { nodes: self.blocks }) } else { Ok(()) }
    }

    fn check_columns(&self, columns: usize) -> Result<(), Error> {
        if columns > self.limits.columns { Err(Error::TooManyColumns { columns }) } else { Ok(()) }
    }

    /// The hierarchy, built from the last entry back, so each block's children are done before it takes them.
    fn finished(self) -> BlockDiagram {
        let (mut blocks, children): (Vec<Option<Block>>, Vec<Vec<usize>>) =
            self.entries.into_iter().map(|entry| (Some(entry.block), entry.children)).unzip();
        for place in (0..blocks.len()).rev() {
            let held: Vec<Block> = children[place].iter().filter_map(|&child| blocks[child].take()).collect();
            if let Some(block) = &mut blocks[place] {
                block.children = held;
            }
        }
        let root = blocks.into_iter().next().flatten();
        let (columns, blocks) = root.map_or((None, Vec::new()), |root| (root.columns, root.children));
        BlockDiagram { columns, blocks, edges: self.edges, classes: self.classes }
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;
    use crate::error::MAX_NODE_CLASSES;

    fn read(source: &str) -> BlockDiagram {
        parse(source, Limits::DRAWN).unwrap()
    }

    fn ids(blocks: &[Block]) -> Vec<&str> {
        blocks.iter().map(|block| block.id.as_str()).collect()
    }

    #[test]
    fn a_block_named_again_takes_its_new_shape_and_label_in_its_first_place() {
        let diagram = read("block\n  a b\n  a(\"A\")\n  a\n");

        assert_eq!(ids(&diagram.blocks), ["a", "b"]);
        assert_eq!((diagram.blocks[0].shape, diagram.blocks[0].label.as_str()), (Shape::Round, "A"));
    }

    #[test]
    fn a_composite_named_like_a_block_before_only_turns_that_block_into_an_empty_composite() {
        let diagram = read("block\n  a\n  block:a\n    b\n  end\n");

        assert_eq!(ids(&diagram.blocks), ["a"]);
        assert_eq!(
            (diagram.blocks[0].shape, diagram.blocks[0].label.as_str(), diagram.blocks[0].children.len()),
            (Shape::Composite, "", 0)
        );
    }

    #[test]
    fn a_class_naming_a_block_not_made_yet_hides_it_and_one_after_a_comma_hides_its_later_changes() {
        assert_eq!(read("block\n  class a,b, c blue\n  a b c d\n").blocks.len(), 1);
        assert_eq!(read("block\n  b\n  class a, b blue\n  b(\"B\")\n").blocks[0].label, "b");
    }

    #[test]
    fn a_space_is_as_many_blocks_named_after_it_and_columns_set_their_composite() {
        let diagram = read("block\n  columns 2\n  block:g\n    columns auto\n    space:2\n  end\n");

        let spaces = &diagram.blocks[0].children;
        assert_eq!((diagram.columns, diagram.blocks[0].columns), (Some(2), None));
        assert_eq!((ids(spaces), spaces[0].label.as_str(), spaces[0].shape), (vec!["id-1-0", "id-1-1"], "id-1", Shape::Space));
    }

    #[test]
    fn a_style_naming_no_block_made_before_it_is_invalid() {
        assert!(parse("block\n  a\n  style a fill:#f00\n", Limits::DRAWN).is_ok());
        assert!(matches!(parse("block\n  style a fill:#f00\n  a\n", Limits::DRAWN), Err(Error::Invalid { .. })));
    }

    #[test]
    fn a_style_looks_its_ids_up_as_one() {
        assert!(matches!(parse("block\n  a b\n  style a,b fill:#f00\n", Limits::DRAWN), Err(Error::Invalid { .. })));
    }

    fn first_style(body: &str) -> Style {
        let diagram = read(&format!("block\n{body}\n"));
        diagram.style(&diagram.blocks[0])
    }

    fn style(css: &str) -> Style {
        Declarations::read(css).unwrap().style()
    }

    #[test]
    fn a_block_takes_its_classes_in_the_order_given_under_its_own_style() {
        let classes = "classDef cold fill:#00f,stroke:#00f\nclassDef hot fill:#f00,stroke:#f00,color:#f00";

        assert_eq!(first_style(&format!("a\n{classes}\nclass a hot\nclass a cold")), style("fill:#00f,stroke:#00f,color:#f00"));
        assert_eq!(first_style(&format!("a\nstyle a fill:#0f0\n{classes}\nclass a hot")), style("fill:#0f0,stroke:#f00,color:#f00"));
    }

    #[test]
    fn a_block_takes_the_default_class_only_while_it_is_given_none() {
        assert_eq!(first_style("a\nclassDef default fill:#0f0"), style("fill:#0f0"));
        assert_eq!(first_style("a\nclassDef default fill:#0f0\nclass a hot"), Style::default());
    }

    #[test]
    fn a_second_style_drops_what_the_first_set() {
        assert_eq!(first_style("a\nstyle a fill:#0f0\nstyle a stroke:#00f"), style("stroke:#00f"));
    }

    #[test]
    fn a_block_given_classes_up_to_the_limit_is_read_and_one_over_refused() {
        let given = |count: usize| parse(&format!("block\n  a\n{}", "  class a hot\n".repeat(count)), Limits::DRAWN).map(|_| ());

        assert_eq!(given(MAX_NODE_CLASSES), Ok(()));
        assert_eq!(given(MAX_NODE_CLASSES + 1), Err(Error::TooManyNodeClasses { classes: MAX_NODE_CLASSES + 1 }));
    }

    #[test]
    fn a_line_gives_its_heads_and_stroke() {
        assert_eq!(Arrow::of(" <-->"), Arrow { start: Some(Head::Point), end: Some(Head::Point), stroke: Stroke::Normal });
        assert_eq!(Arrow::of("x==o"), Arrow { start: Some(Head::Cross), end: Some(Head::Circle), stroke: Stroke::Thick });
        assert_eq!(Arrow::of("-.-"), Arrow { start: None, end: None, stroke: Stroke::Dotted });
    }
}
