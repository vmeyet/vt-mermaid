//! The `.*direction\s+XX[^\n]*` rule jison lexers share: a line naming a direction is one token from anywhere on it
//! before that name, whatever else it holds; and the four names most of them take.

use super::is_space;
use super::lexer::{is_line_end, until};

/// The way a diagram's ranks go, as every kind but the flowchart names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    TB,
    BT,
    RL,
    LR,
}

impl Direction {
    pub(crate) const fn flow(self) -> vt_canvas::Direction {
        match self {
            Self::TB => vt_canvas::Direction::Down,
            Self::BT => vt_canvas::Direction::Up,
            Self::RL => vt_canvas::Direction::Left,
            Self::LR => vt_canvas::Direction::Right,
        }
    }
}

/// In the order the rules look for them: a line naming several goes by the first of these.
pub(crate) const UPPER_CASE: [(&str, Direction); 4] =
    [("TB", Direction::TB), ("BT", Direction::BT), ("RL", Direction::RL), ("LR", Direction::LR)];

/// [`UPPER_CASE`] for a lexer that ignores case.
pub(crate) const LOWER_CASE: [(&str, Direction); 4] =
    [("tb", Direction::TB), ("bt", Direction::BT), ("rl", Direction::RL), ("lr", Direction::LR)];

/// Every `direction\s+XX` of a text, found once so a long line is not read again for each of its tokens.
#[derive(Debug)]
pub(crate) struct Directions<'a, D> {
    text: &'a str,
    /// In the order the rules try them: a line naming several goes by the first of these.
    names: &'a [(&'a str, D)],
    mentions: Vec<Mention<D>>,
}

/// A `direction\s+XX`: where its line and it start, and where its name ends, on a line below when spaces run over one.
#[derive(Debug)]
struct Mention<D> {
    line_start: usize,
    start: usize,
    end: usize,
    direction: D,
}

impl<'a, D: Copy + PartialEq> Directions<'a, D> {
    /// The directions `text` names as `names` writes them.
    pub(crate) fn exact(text: &'a str, names: &'a [(&'a str, D)]) -> Self {
        Self { text, names, mentions: mentions(text, names) }
    }

    /// The directions `text` names in any case, `names` in lower case.
    pub(crate) fn ignoring_case(text: &'a str, names: &'a [(&'a str, D)]) -> Self {
        Self { text, names, mentions: mentions(&text.to_ascii_lowercase(), names) }
    }

    /// The direction named ahead of `position` on its line and the length of the token from there: up to the end of the
    /// line the last mention of that direction ends on.
    pub(crate) fn token(&self, position: usize) -> Option<(D, usize)> {
        let from = self.mentions.partition_point(|mention| mention.start < position);
        let to = self.mentions.partition_point(|mention| mention.line_start <= position);
        let ahead = self.mentions.get(from..to)?;
        let last = self.names.iter().find_map(|&(_, direction)| ahead.iter().rfind(|mention| mention.direction == direction))?;
        let end = last.end + until(&self.text[last.end..], |char| char == '\n');
        Some((last.direction, end - position))
    }
}

fn mentions<D: Copy>(text: &str, names: &[(&str, D)]) -> Vec<Mention<D>> {
    let mut mentions = Vec::new();
    let mut line_start = 0;
    for line in text.split_inclusive(is_line_end) {
        mentions.extend(line.match_indices("direction").filter_map(|(at, word)| {
            let start = line_start + at;
            let written = text[start + word.len()..].strip_prefix(is_space)?.trim_start_matches(is_space);
            let &(name, direction) = names.iter().find(|(name, _)| written.starts_with(name))?;
            Some(Mention { line_start, start, end: text.len() - written.len() + name.len(), direction })
        }));
        line_start += line.len();
    }
    mentions
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAMES: [(&str, char); 2] = [("TB", 'v'), ("LR", '>')];

    #[test]
    fn a_direction_makes_one_token_from_anywhere_before_it_to_the_end_of_its_line() {
        let directions = Directions::exact("a direction LR b\nc", &NAMES);

        assert_eq!([0, 2, 3, 17].map(|position| directions.token(position)), [Some(('>', 16)), Some(('>', 14)), None, None]);
    }

    #[test]
    fn a_line_naming_several_directions_goes_by_the_first_tried_up_to_its_last_mention() {
        let directions = Directions::exact("direction TB direction LR direction TB\n", &NAMES);

        assert_eq!([0, 27].map(|position| directions.token(position)), [Some(('v', 38)), None]);
    }

    #[test]
    fn a_direction_named_on_the_next_line_ends_the_token_there() {
        assert_eq!(Directions::exact("direction\n  LR x\ny", &NAMES).token(0), Some(('>', 16)));
    }

    #[test]
    fn a_direction_counts_in_any_case_only_where_case_is_ignored() {
        let text = "DIRECTION lr";

        assert_eq!(Directions::ignoring_case(text, &[("lr", '>')]).token(0), Some(('>', 12)));
        assert_eq!(Directions::exact(text, &NAMES).token(0), None);
    }
}
