//! What a git graph draws: its title, its branches in order, then its commits in order, each with the links to its
//! parents, the id written for it and its tags.

use vt_canvas::LineKind;

use super::parse::{self, CommitType, Direction, GitGraph, Limits};
use crate::error::Error;
use crate::label::Label;
use crate::markup::Markup;
use crate::source::{Prepared, entity};

/// A git graph as it is drawn. Mermaid draws its texts as SVG text, which shows markup as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Diagram {
    pub(super) title: Option<String>,
    pub(super) direction: Direction,
    /// Branch names, in the order their lanes are drawn.
    pub(super) branches: Vec<Label>,
    pub(super) commits: Vec<Commit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Commit {
    /// Its branch's place in [`Diagram::branches`].
    pub(super) branch: usize,
    /// What it is drawn as: a merge as the type it names.
    pub(super) kind: CommitType,
    pub(super) links: Vec<Link>,
    /// The id written for it; mermaid draws none on a cherry-pick or on a merge without one.
    pub(super) id: Option<Label>,
    pub(super) tags: Vec<Label>,
}

/// A line from a commit's parent into it: dashed from the commit a cherry-pick takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Link {
    /// The parent's place in [`Diagram::commits`].
    pub(super) parent: usize,
    pub(super) kind: LineKind,
    /// Whether it brings another branch into a merge: mermaid draws it as part of that branch.
    pub(super) merges: bool,
}

impl Diagram {
    pub(super) fn read(prepared: &Prepared) -> Result<Self, Error> {
        let graph = parse::read(prepared, Limits::DRAWN)?;
        let title = prepared.drawn_title(graph.title.as_deref());
        Ok(Self::new(graph, title))
    }

    fn new(graph: GitGraph, title: Option<String>) -> Self {
        Self {
            title,
            direction: graph.direction,
            branches: graph.branches.iter().map(|name| label(name)).collect(),
            commits: graph.commits.into_iter().map(Commit::from).collect(),
        }
    }
}

impl From<parse::Commit> for Commit {
    fn from(commit: parse::Commit) -> Self {
        let picked = commit.commit_type == CommitType::CherryPick;
        let links = commit.parents.iter().enumerate().map(|(index, &parent)| Link {
            parent,
            kind: if picked && index > 0 { LineKind::Dashed } else { LineKind::Light },
            merges: commit.commit_type == CommitType::Merge && index > 0,
        });
        Self {
            branch: commit.branch,
            kind: commit.custom_type.unwrap_or(commit.commit_type),
            links: links.collect(),
            id: commit.id.as_deref().filter(|_| !picked).map(label),
            tags: commit.tags.iter().map(|tag| label(&format!("[{tag}]"))).collect(),
        }
    }
}

fn label(text: &str) -> Label {
    Label::as_written(&entity::decoded(text), Markup::None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn ids(diagram: &Diagram) -> Vec<Option<&str>> {
        diagram.commits.iter().map(|commit| commit.id.as_ref().map(|id| id.lines[0].as_str())).collect()
    }

    #[test]
    fn only_written_ids_are_drawn_and_never_on_a_merge_without_one_or_a_cherry_pick() {
        let diagram = read(
            "gitGraph\n  commit\n  commit id: \"a\"\n  branch b\n  commit id: \"c\"\n  checkout main\n  merge b\n  merge b id: \"m\"\n  \
             cherry-pick id: \"c\"",
        );

        assert_eq!(ids(&diagram), [None, Some("a"), Some("c"), None, Some("m"), None]);
    }

    #[test]
    fn a_merge_is_drawn_as_the_type_it_names() {
        let diagram = read("gitGraph\n  commit\n  branch b\n  commit\n  checkout main\n  merge b type: HIGHLIGHT");

        assert_eq!(diagram.commits[2].kind, CommitType::Highlight);
    }

    #[test]
    fn the_link_from_the_commit_a_cherry_pick_takes_is_dashed() {
        let diagram = read("gitGraph\n  commit\n  branch b\n  commit id: \"x\"\n  checkout main\n  commit\n  cherry-pick id: \"x\"");

        let kinds: Vec<LineKind> = diagram.commits[3].links.iter().map(|link| link.kind).collect();
        assert_eq!(kinds, [LineKind::Light, LineKind::Dashed]);
    }

    #[test]
    fn texts_show_the_characters_their_entities_name_in_brackets_for_tags() {
        let diagram = read("gitGraph\n  commit id: \"a #amp; b\" tag: \"<b>v1</b>\"");

        assert_eq!(ids(&diagram), [Some("a & b")]);
        assert_eq!(diagram.commits[0].tags[0].lines, ["[<b>v1</b>]"]);
    }
}
