//! What a mindmap draws: its topics as an outline, each with its icon before its text, texts decoded.

use super::parse::{self, Limits, Topic};
use crate::Role;
use crate::error::Error;
use crate::label::icon;
use crate::markup::Markup;
use crate::outline::{Item, Outline};
use crate::source::{Prepared, entity};

/// Branches drawn before their colours start over: mermaid's theme has 12, the first for the root.
const COLOURS: u8 = 11;

/// Reads `prepared`, refusing anything but a mindmap within the limits `render` draws. The front matter's title is drawn
/// too, though mermaid 12 leaves it out.
pub(super) fn read(prepared: &Prepared) -> Result<Outline, Error> {
    let topics = parse::read(prepared, Limits::DRAWN)?;
    let items = topics.iter().zip(branches(&topics)).map(|(topic, branch)| Item { parent: topic.parent, text: text(topic), branch });
    let items = items.collect();
    Ok(Outline { title: prepared.drawn_title(None), items, markup: Markup::TagsAndMarkdown })
}

/// The branch each topic is part of: each child of the root starts one, none for the root itself.
fn branches(topics: &[Topic]) -> Vec<Option<Role>> {
    let mut branches: Vec<Option<Role>> = Vec::with_capacity(topics.len());
    let mut started = 0;
    for topic in topics {
        let branch = topic.parent.map(|parent| {
            branches[parent].unwrap_or_else(|| {
                started += 1;
                Role::series(started - 1, COLOURS)
            })
        });
        branches.push(branch);
    }
    branches
}

/// The topic's text after its icon's symbol, if it has one that draws.
fn text(topic: &Topic) -> String {
    let text = entity::decoded(&topic.text);
    match topic.icon.as_deref().and_then(icon::of_classes) {
        Some(symbol) => format!("{symbol} {text}"),
        None => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    fn read(source: &str) -> Outline {
        super::read(&source::prepare(source)).unwrap()
    }

    fn texts(body: &str) -> Vec<String> {
        read(&format!("mindmap\n{body}")).items.into_iter().map(|item| item.text).collect()
    }

    #[test]
    fn a_topic_draws_its_text_and_never_its_id() {
        assert_eq!(texts("root((The root))\n a[\"one #amp; two\"]\n b"), ["The root", "one & two", "b"]);
    }

    #[test]
    fn each_topic_is_part_of_the_branch_its_top_level_topic_starts_and_the_twelfth_starts_over() {
        let items = read("mindmap\nroot\n a\n  b\n   c\n d\n  e").items;
        let branches: Vec<Option<Role>> = items.into_iter().map(|item| item.branch).collect();
        assert_eq!(branches, [None, Some(0), Some(0), Some(0), Some(1), Some(1)].map(|branch| branch.map(Role::Series)));

        let twelve = read(&format!("mindmap\nroot\n{}", " a\n".repeat(12))).items;
        assert_eq!([twelve[11].branch, twelve[12].branch], [Some(Role::Series(10)), Some(Role::Series(0))]);
    }

    #[test]
    fn an_icon_stands_before_its_topic_and_one_without_a_symbol_is_left_out() {
        assert_eq!(texts("a\n b\n ::icon(fa fa-star)\n c\n ::icon(mdi mdi-unknown)"), ["a", "★ b", "c"]);
    }

    #[test]
    fn the_front_matter_s_title_is_drawn() {
        assert_eq!(read("---\ntitle: Tom & Ann\n---\nmindmap\n a").title, Some("Tom & Ann".to_owned()));
        assert_eq!(read("mindmap\n a").title, None);
    }
}
