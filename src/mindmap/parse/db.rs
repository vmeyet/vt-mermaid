//! Mermaid's mindmap db (`mindmapDb.ts`): the tree the statements make, in the order written.

use super::{Invalid, Limits};
use crate::error::Error;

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

/// A topic as mermaid's db holds it once the source is read, a node there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::mindmap) struct Topic {
    /// Where its parent is among the topics, always before it; none for the root, the first.
    pub(in crate::mindmap) parent: Option<usize>,
    pub(in crate::mindmap) id: String,
    pub(in crate::mindmap) text: String,
    pub(in crate::mindmap) shape: Shape,
    /// The last `::icon(…)` written before the next topic.
    pub(in crate::mindmap) icon: Option<String>,
    /// The last `:::` written before the next topic.
    pub(in crate::mindmap) class: Option<String>,
}

/// The outline mermaid draws around a topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::mindmap) enum Shape {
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

/// The topics `statements` make, in the order written: each after its parent, siblings in order. Refused once there are
/// more than `limits` allow.
pub(super) fn apply(statements: Vec<Statement>, limits: Limits) -> Result<Vec<Topic>, Error> {
    let mut topics: Vec<Topic> = Vec::new();
    let mut branch = Branch::default();
    for statement in statements {
        match statement {
            Statement::Topic { indent, id, text, shape } => {
                let parent = branch.parent(indent);
                if parent.is_none() && !topics.is_empty() {
                    return Err(Invalid::SecondRoot { text }.into());
                }
                branch.push(indent, topics.len());
                topics.push(Topic { parent, id, text, shape, icon: None, class: None });
                if topics.len() > limits.topics {
                    return Err(Error::TooManyTopics { topics: topics.len() });
                }
            }
            Statement::Icon(icon) => last(&mut topics)?.icon = Some(icon),
            Statement::Class(class) => last(&mut topics)?.class = Some(class),
        }
    }
    Ok(topics)
}

/// The topic an icon or a class goes to; mermaid's db fails on one written before any topic.
fn last(topics: &mut [Topic]) -> Result<&mut Topic, Invalid> {
    topics.last_mut().ok_or(Invalid::NoTopic)
}

/// The topics a next one may go under: the last one and its ancestors, the root first, each less indented than the next.
#[derive(Debug, Default)]
struct Branch {
    open: Vec<Open>,
}

#[derive(Debug, Clone, Copy)]
struct Open {
    indent: usize,
    topic: usize,
}

impl Branch {
    /// `getParent`: the last topic written less indented than `indent`. Those indented as much or more close, as no later
    /// topic goes under them before one of `indent`.
    fn parent(&mut self, indent: usize) -> Option<usize> {
        while self.open.last().is_some_and(|open| open.indent >= indent) {
            self.open.pop();
        }
        self.open.last().map(|open| open.topic)
    }

    fn push(&mut self, indent: usize, topic: usize) {
        self.open.push(Open { indent, topic });
    }
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    fn read(body: &str) -> Result<Vec<Topic>, Error> {
        parse(&format!("mindmap\n{body}\n"), Limits::DRAWN)
    }

    /// Each topic of `body` under its parent's text.
    fn parents(body: &str) -> Vec<(Option<String>, String)> {
        let topics = read(body).unwrap();
        topics.iter().map(|topic| (topic.parent.map(|parent| topics[parent].text.clone()), topic.text.clone())).collect()
    }

    fn under(parent: &str, text: &str) -> (Option<String>, String) {
        (Some(parent.to_owned()), text.to_owned())
    }

    #[test]
    fn a_topic_goes_under_the_last_one_less_indented() {
        let read = parents("root\n  a\n    b\n  c\n   d");

        assert_eq!(read, [(None, "root".to_owned()), under("root", "a"), under("a", "b"), under("root", "c"), under("c", "d")]);
    }

    #[test]
    fn a_topic_indented_between_two_levels_is_the_sibling_of_the_deeper_one() {
        assert_eq!(parents("root\n  a\n      b\n    c")[2..], [under("a", "b"), under("a", "c")]);
    }

    #[test]
    fn a_tab_indents_as_one_space() {
        assert_eq!(parents("root\n  a\n\tb")[1..], [under("root", "a"), under("root", "b")]);
    }

    #[test]
    fn a_second_root_is_refused_by_name() {
        let reason = "a mindmap has one root, and \"b\" is not indented under it".to_owned();

        assert_eq!(read("  a\n  b"), Err(Error::Invalid { reason: reason.clone() }));
        assert_eq!(read("  a\n b"), Err(Error::Invalid { reason }));
    }

    #[test]
    fn the_last_icon_and_the_last_class_after_a_topic_count() {
        let topics = read("a\n  b\n  ::icon(x)\n:::c\n  ::icon(fa fa-y)").unwrap();

        assert_eq!((topics[0].icon.as_deref(), topics[0].class.as_deref()), (None, None));
        assert_eq!((topics[1].icon.as_deref(), topics[1].class.as_deref()), (Some("fa fa-y"), Some("c")));
    }

    #[test]
    fn an_icon_or_a_class_before_any_topic_is_refused() {
        let refused = Err(Error::Invalid { reason: "an icon or a class comes before any topic".to_owned() });

        assert_eq!(read("::icon(x)"), refused);
        assert_eq!(read(":::x"), refused);
    }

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
