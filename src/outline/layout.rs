//! Where each text of an outline goes, and the lines joining it to its parent.

use vt_canvas::Point;

use super::{Item, MAX_COLUMNS, Outline};
use crate::Role;
use crate::error::Error;
use crate::label::{Label, Wrap};
use crate::settings::Settings;

/// Longest word kept whole while connectors may still get shorter.
const WHOLE_WORD: usize = 30;
/// Longest word kept whole whatever the width: a narrower column of broken words is no longer read.
const SHORT_WORD: usize = 10;
/// Columns from a parent's text to its children's with long connectors, `├── `.
const LONG: u16 = 4;
/// The same with short ones, `├ `.
const SHORT: u16 = 2;

/// How tightly an outline is placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Fit {
    /// Columns from a parent's text to its children's.
    step: u16,
    /// Columns of the longest word kept whole where a line is narrower.
    word: usize,
}

impl Fit {
    /// Every fit, the easiest to read first.
    pub(super) const ALL: [Self; 4] = [
        Self { step: LONG, word: WHOLE_WORD },
        Self { step: SHORT, word: WHOLE_WORD },
        Self { step: LONG, word: SHORT_WORD },
        Self { step: SHORT, word: SHORT_WORD },
    ];
}

/// An outline placed, each part where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) texts: Vec<Text>,
    pub(super) trunks: Vec<Trunk>,
    pub(super) branches: Vec<Branch>,
}

/// A text's lines from `at` down.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
    pub(super) role: Role,
}

impl Text {
    fn right(&self) -> u16 {
        self.at.x.saturating_add(self.label.width)
    }

    fn bottom(&self) -> u16 {
        self.at.y.saturating_add(self.label.height())
    }
}

/// The line down from a text, under its first column, to its last child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Trunk {
    pub(super) x: u16,
    /// The last row of the text, which is drawn over the line's start.
    pub(super) from_y: u16,
    pub(super) to_y: u16,
    pub(super) role: Role,
}

/// The line from a trunk to a child, its last column left blank before the child's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Branch {
    pub(super) y: u16,
    pub(super) from_x: u16,
    pub(super) to_x: u16,
    pub(super) role: Role,
}

impl Layout {
    /// `outline` placed as `fit` says, each text wrapped to the width its depth leaves; too wide when that is less than
    /// its longest word kept whole.
    pub(super) fn new(outline: &Outline, fit: Fit, settings: Settings) -> Result<Self, Error> {
        let texts = texts(outline, fit, settings);
        let width = texts.iter().map(Text::right).max().unwrap_or(0);
        if width > settings.max_width {
            return Err(Error::TooWide { width: usize::from(width), max_width: usize::from(settings.max_width) });
        }
        let height = texts.last().map_or(0, Text::bottom);
        Ok(Self { width, height, trunks: trunks(&outline.items, &texts), branches: branches(&outline.items, &texts), texts })
    }
}

/// Each item's text under the one before it, `fit.step` columns right of its parent's.
fn texts(outline: &Outline, fit: Fit, settings: Settings) -> Vec<Text> {
    let mut texts: Vec<Text> = Vec::with_capacity(outline.items.len());
    for item in &outline.items {
        let x = item.parent.map_or(0, |parent| texts[parent].at.x.saturating_add(fit.step));
        let columns = usize::from(settings.max_width.saturating_sub(x).min(MAX_COLUMNS));
        let wrap = Wrap { columns, word: columns.max(fit.word), long_words: settings.long_words };
        let y = texts.last().map_or(0, Text::bottom);
        let label = Label::broken_as_written(&item.text, outline.markup, wrap);
        texts.push(Text { label, at: Point::new(x, y), role: text_role(&outline.items, item) });
    }
    texts
}

/// The branch `item` starts, so its name says whose lines are in that role; plain text for any other.
fn text_role(items: &[Item], item: &Item) -> Role {
    let parent_branch = item.parent.and_then(|parent| items[parent].branch);
    item.branch.filter(|_| parent_branch.is_none()).unwrap_or(Role::Label)
}

/// What the lines of `item`'s branch are drawn for.
fn line_role(item: &Item) -> Role {
    item.branch.unwrap_or(Role::Edge)
}

/// A line down from each text with children.
fn trunks(items: &[Item], texts: &[Text]) -> Vec<Trunk> {
    let trunk = |((item, text), last_child): ((&Item, &Text), Option<usize>)| {
        let to_y = texts[last_child?].at.y;
        Some(Trunk { x: text.at.x, from_y: text.bottom().saturating_sub(1), to_y, role: line_role(item) })
    };
    items.iter().zip(texts).zip(last_children(items)).filter_map(trunk).collect()
}

/// The last child of each item, if any.
fn last_children(items: &[Item]) -> Vec<Option<usize>> {
    let mut last = vec![None; items.len()];
    for (index, item) in items.iter().enumerate() {
        if let Some(parent) = item.parent {
            last[parent] = Some(index);
        }
    }
    last
}

fn branches(items: &[Item], texts: &[Text]) -> Vec<Branch> {
    let branch = |(item, text): (&Item, &Text)| {
        Some(Branch { y: text.at.y, from_x: texts[item.parent?].at.x, to_x: text.at.x - 1, role: line_role(item) })
    };
    items.iter().zip(texts).filter_map(branch).collect()
}
