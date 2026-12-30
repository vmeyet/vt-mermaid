//! What a mindmap draws: its topics as an outline, each with its icon before its text, texts decoded.

use super::parse::{self, Limits, Topic};
use crate::error::Error;
use crate::label::icon;
use crate::markup::Markup;
use crate::outline::{Item, Outline};
use crate::source::{Prepared, entity};

/// Reads `prepared`, refusing anything but a mindmap within the limits `render` draws. The front matter's title is drawn
/// too, though mermaid 12 leaves it out.
pub(super) fn read(prepared: &Prepared) -> Result<Outline, Error> {
    let topics = parse::read(prepared, Limits::DRAWN)?;
    let items = topics.iter().map(|topic| Item { parent: topic.parent, text: text(topic) }).collect();
    Ok(Outline { title: prepared.drawn_title(None), items, markup: Markup::TagsAndMarkdown })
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
    fn an_icon_stands_before_its_topic_and_one_without_a_symbol_is_left_out() {
        assert_eq!(texts("a\n b\n ::icon(fa fa-star)\n c\n ::icon(mdi mdi-unknown)"), ["a", "★ b", "c"]);
    }

    #[test]
    fn the_front_matter_s_title_is_drawn() {
        assert_eq!(read("---\ntitle: Tom & Ann\n---\nmindmap\n a").title, Some("Tom & Ann".to_owned()));
        assert_eq!(read("mindmap\n a").title, None);
    }
}
