//! What the grammar hands mermaid's block db (`blockDB.ts`): blocks as statements name them, their shapes, and the
//! heads and stroke of a link.

use super::lexer::Direction;
use crate::source::is_space;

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
    /// `class`: the ids it names, as written.
    Class(String),
    /// `style`: the ids it names, as written, and whether it sets any style.
    Style {
        ids: String,
        styled: bool,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_gives_its_heads_and_stroke() {
        assert_eq!(Arrow::of(" <-->"), Arrow { start: Some(Head::Point), end: Some(Head::Point), stroke: Stroke::Normal });
        assert_eq!(Arrow::of("x==o"), Arrow { start: Some(Head::Cross), end: Some(Head::Circle), stroke: Stroke::Thick });
        assert_eq!(Arrow::of("-.-"), Arrow { start: None, end: None, stroke: Stroke::Dotted });
    }
}
