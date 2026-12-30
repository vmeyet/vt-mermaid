//! The styles of classes, as `classDb.ts` applies them: each statement as it is read, so of a `classDef` and a `style`, or
//! of two of them, the one written last wins, `classDef default` too.
//!
//! Mermaid 12 draws nothing of a `classDef` written before a class is given it, where mermaid 13 draws it: it is drawn here
//! under all mermaid 12 does draw.

use std::collections::HashMap;

use crate::error::Error;
use crate::style::{self, Classes, Declarations, Style};

/// The class every class has.
const DEFAULT: &str = "default";

/// The style classes defined so far, and the classes given each one, defined or not.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct StyleSheet {
    pub(super) defined: Classes,
    holders: HashMap<String, Vec<usize>>,
}

/// The styles given to one class.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::class) struct Styling {
    /// The style classes given to it, but `default`, in turn.
    pub(super) given: Vec<String>,
    /// What they set before it was given them.
    before: Declarations,
    /// Each `classDef` read since of a style class it has, and each `style`, in turn.
    pub(super) applied: Declarations,
}

impl StyleSheet {
    /// The styling of a class just added at `index`.
    pub(super) fn styling_of_new(&mut self, index: usize) -> Styling {
        self.holders.entry(DEFAULT.to_owned()).or_default().push(index);
        Styling { before: self.defined.declared(DEFAULT), ..Styling::default() }
    }

    /// `styling`, of the class at `index`, once given `style_class`; refused past the most a node may have.
    pub(super) fn given(&mut self, styling: &Styling, index: usize, style_class: &str) -> Result<Styling, Error> {
        style::check_node_classes(styling.given.len() + 1)?;
        let holders = self.holders.entry(style_class.to_owned()).or_default();
        if !holders.contains(&index) {
            holders.push(index);
        }
        let given = [styling.given.as_slice(), &[style_class.to_owned()]].concat();
        Ok(Styling { given, before: styling.before.then(self.defined.declared(style_class)), applied: styling.applied })
    }

    /// Defines `style_class`, or adds to it, and gives the places of the classes that have it.
    pub(super) fn define(&mut self, style_class: &str, declarations: Declarations) -> Result<&[usize], Error> {
        self.defined.define(style_class, declarations)?;
        Ok(self.holders.get(style_class).map_or(&[], Vec::as_slice))
    }
}

impl Styling {
    pub(super) fn apply(&mut self, declarations: Declarations) {
        self.applied = self.applied.then(declarations);
    }

    pub(in crate::class) fn style(&self) -> Style {
        self.before.then(self.applied).style()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Limits, parse};
    use super::*;
    use crate::error::{MAX_NODE_CLASSES, MAX_STYLED_IDS};

    fn read(body: &str) -> Result<Style, Error> {
        parse(&format!("classDiagram\n{body}\n"), Limits::DRAWN).map(|diagram| diagram.classes[0].styling.style())
    }

    fn style(css: &str) -> Result<Style, Error> {
        Declarations::read(css).map(Declarations::style)
    }

    #[test]
    fn of_a_class_and_a_style_the_last_written_wins() {
        assert_eq!(read("class A:::hot\nstyle A fill:#0f0\nclassDef hot fill:#f00"), style("fill:#f00"));
        assert_eq!(read("class A:::hot\nclassDef hot fill:#f00\nstyle A fill:#0f0"), style("fill:#0f0"));
    }

    #[test]
    fn of_two_classes_the_last_defined_wins_whatever_the_order_they_are_given_in() {
        let given = "class A\ncssClass \"A\" hot\ncssClass \"A\" cold";

        assert_eq!(read(&format!("{given}\nclassDef cold fill:#00f\nclassDef hot fill:#f00")), style("fill:#f00"));
    }

    #[test]
    fn a_default_class_wins_over_a_class_defined_before_it() {
        assert_eq!(read("class A:::hot\nclassDef hot fill:#f00\nclassDef default fill:#0f0"), style("fill:#0f0"));
        assert_eq!(read("class A:::hot\nclassDef default fill:#0f0\nclassDef hot fill:#f00"), style("fill:#f00"));
    }

    /// As mermaid 13 does: mermaid 12 leaves these out.
    #[test]
    fn a_class_defined_before_it_is_given_is_drawn_under_every_other_style() {
        assert_eq!(read("classDef hot fill:#f00,stroke:#a00\nclass A:::hot\nstyle A fill:#0f0"), style("fill:#0f0,stroke:#a00"));
        assert_eq!(read("classDef default fill:#0f0\nclass A"), style("fill:#0f0"));
    }

    #[test]
    fn a_list_gives_a_style_class_to_each_class_there_by_its_name_without_its_type() {
        let source = "classDiagram\nclass A~T~\nclass B\ncssClass \"A,B,C\" hot\nclass C\nclassDef hot fill:#f00\n";

        let styles: Vec<Style> = parse(source, Limits::DRAWN).unwrap().classes.iter().map(|class| class.styling.style()).collect();
        assert_eq!(styles, [style("fill:#f00").unwrap(), style("fill:#f00").unwrap(), Style::default()]);
    }

    #[test]
    fn a_class_given_style_classes_up_to_the_limit_is_read_and_one_over_refused() {
        let given = |count: usize| read(&format!("class A\n{}", "cssClass \"A\" hot\n".repeat(count))).map(|_| ());

        assert_eq!(given(MAX_NODE_CLASSES), Ok(()));
        assert_eq!(given(MAX_NODE_CLASSES + 1), Err(Error::TooManyNodeClasses { classes: MAX_NODE_CLASSES + 1 }));
    }

    #[test]
    fn a_statement_names_as_many_as_the_limit_and_one_over_is_refused() {
        let names = |count: usize| vec!["A"; count].join(",");
        for (over, statement) in [
            (MAX_STYLED_IDS, format!("cssClass \"{}\" hot", names(1))),
            (MAX_STYLED_IDS, format!("classDef {} fill:#f00", names(MAX_STYLED_IDS))),
        ] {
            assert_eq!(read(&format!("class A\n{statement}")).map(|_| ()), Ok(()), "{over}");
        }
        let refused = Err(Error::TooManyStyledIds { ids: MAX_STYLED_IDS + 1 });
        assert_eq!(read(&format!("class A\ncssClass \"{}\" hot", names(MAX_STYLED_IDS + 1))).map(|_| ()), refused);
        assert_eq!(read(&format!("class A\nclassDef {} fill:#f00", names(MAX_STYLED_IDS + 1))).map(|_| ()), refused);
    }
}
