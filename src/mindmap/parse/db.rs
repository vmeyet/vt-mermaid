//! What the grammar's actions hand mermaid's mindmap db (`mindmapDb.ts`), in the order written.

/// A statement, as the grammar's actions hand it to the db.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Statement {
    Topic {
        /// Spaces before it on its line.
        indent: usize,
        id: String,
        text: String,
        shape: Shape,
    },
    /// The icon of the last topic written.
    Icon(String),
    /// The CSS classes of the last topic written.
    Class(String),
}

/// The outline mermaid draws around a topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shape {
    Plain,
    Rounded,
    Square,
    Circle,
    Cloud,
    Bang,
    Hexagon,
}

impl Shape {
    /// `getType`: the opening mark says the shape, whatever closes it, but for a single `(`.
    pub(super) fn between(start: &str, end: &str) -> Self {
        match start {
            "[" => Self::Square,
            "(" if end == ")" => Self::Rounded,
            "(" | ")" => Self::Cloud,
            "((" => Self::Circle,
            "))" => Self::Bang,
            "{{" => Self::Hexagon,
            _ => Self::Plain,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_follows_the_mark_opening_it() {
        let shapes = [("[", "]"), ("(", ")"), ("((", "))"), (")", "("), ("))", "(("), ("{{", "}}"), ("-)", "(-")];

        assert_eq!(
            shapes.map(|(start, end)| Shape::between(start, end)),
            [Shape::Square, Shape::Rounded, Shape::Circle, Shape::Cloud, Shape::Bang, Shape::Hexagon, Shape::Plain]
        );
    }

    #[test]
    fn a_parenthesis_closed_by_another_mark_is_a_cloud_and_any_other_mark_may_close_a_shape() {
        assert_eq!((Shape::between("(", "]"), Shape::between("[", "))")), (Shape::Cloud, Shape::Square));
    }
}
