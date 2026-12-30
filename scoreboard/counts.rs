//! The counts vt-mermaid draws on one line standing for several edges, `──×4──▸` or `──read ×4──▸`: the arrowheads they
//! stand for.

use std::collections::HashSet;

use crate::lines::{Network, Rectangle, at, network, ways};

/// A count as drawn: the text of its line when it has one, `×` and the digits after it, on one row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Count {
    row: usize,
    /// The first cell of its text, else of its `×`, and the one past its last digit.
    from: usize,
    past: usize,
    edges: usize,
}

/// The arrowheads the counts of a drawing stand for beyond those drawn: one less than the count for each head of its line.
pub(crate) fn counted_arrows(grid: &[Vec<char>], boxes: &[Rectangle], heads: &str) -> usize {
    let borders: HashSet<(usize, usize)> = boxes.iter().flat_map(|found| found.border()).collect();
    let counts = grid.iter().enumerate().flat_map(|(row, cells)| counts(row, cells, heads));
    counts.map(|count| (count.edges.saturating_sub(1)) * heads_of(grid, &borders, heads, count)).sum()
}

/// Every `×` and digits of a row that a space or a line has on each side.
fn counts<'a>(row: usize, cells: &'a [char], heads: &'a str) -> impl Iterator<Item = Count> + 'a {
    let clear = |column: Option<usize>| column.and_then(|column| cells.get(column)).is_none_or(|&glyph| glyph == ' ' || ways(glyph) != 0);
    (0..cells.len()).filter(|&column| cells[column] == '×').filter_map(move |from| {
        let digits: String = cells[from + 1..].iter().take_while(|glyph| glyph.is_ascii_digit()).collect();
        let past = from + 1 + digits.len();
        let edges = digits.parse().ok()?;
        (clear(from.checked_sub(1)) && clear(Some(past))).then_some(Count { row, from: text_start(cells, heads, from), past, edges })
    })
}

/// The first cell of the text a space parts from the `×` at `sign`, back to a line, a head or two spaces; `sign` itself without a
/// text.
fn text_start(cells: &[char], heads: &str, sign: usize) -> usize {
    let is_text = |column: usize| cells[column] != ' ' && ways(cells[column]) == 0 && !heads.contains(cells[column]);
    let goes_on = |column: usize| is_text(column) || (cells[column] == ' ' && column > 0 && is_text(column - 1));
    (0..sign).rev().take_while(|&column| goes_on(column)).last().unwrap_or(sign)
}

/// How many heads the line of `count` ends on, 0 to 2: the level line the count cuts, else the one a cell left of it or right
/// of it, else the upright one it cuts, else one above or below it.
fn heads_of(grid: &[Vec<char>], borders: &HashSet<(usize, usize)>, heads: &str, count: Count) -> usize {
    let Count { row, from, past, .. } = count;
    let line = |row: Option<usize>, column: Option<usize>| {
        let (row, column) = (row?, column?);
        let on_line = ways(at(grid, row, column)) != 0 && !borders.contains(&(row, column));
        on_line.then(|| network(grid, borders, heads, (row, column, false)).0)
    };
    let end = |row: Option<usize>, column: usize| {
        let head = row.filter(|&row| heads.contains(at(grid, row, column)));
        head.map(|row| Network::head((row, column))).or_else(|| line(row, Some(column)))
    };
    let (above, below) = (row.checked_sub(1), Some(row + 1));
    if let Some(sides) = line(Some(row), from.checked_sub(1)).zip(line(Some(row), Some(past))) {
        return heads_of_cut(&sides.into());
    }
    if let Some(beside) = line(Some(row), from.checked_sub(2)).or_else(|| line(Some(row), Some(past + 1))) {
        return heads_of_whole(&beside);
    }
    if let Some(sides) = (from..past).find_map(|column| end(above, column).zip(end(below, column))) {
        return heads_of_cut(&sides.into());
    }
    let along = |row: Option<usize>| (from..past).find_map(|column| line(row, Some(column)));
    along(above).or_else(|| along(below)).map_or(0, |line| heads_of_whole(&line))
}

fn heads_of_cut(sides: &[Network; 2]) -> usize {
    let sure = sides.iter().filter(|side| only_heads(side, 1)).count();
    sure.max(usize::from(sides.iter().any(|side| !side.arrowheads.is_empty())))
}

fn heads_of_whole(line: &Network) -> usize {
    line.arrowheads.len().min(if only_heads(line, 0) { 2 } else { 1 })
}

/// Whether a line ends only on heads, but for the `cuts` a count makes in it.
fn only_heads(line: &Network, cuts: usize) -> bool {
    !line.arrowheads.is_empty() && line.sources == 0 && line.loose <= cuts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lines::{ARROWS, boxes};

    fn counted(text: &str) -> usize {
        let grid: Vec<Vec<char>> = text.lines().map(|row| row.chars().collect()).collect();
        counted_arrows(&grid, &boxes(&grid), ARROWS)
    }

    #[test]
    fn a_count_on_a_line_stands_for_its_arrow_once_more_per_edge() {
        assert_eq!(counted("┌───┐       ┌───┐\n│ A ├──×4──►│ B │\n└───┘       └───┘"), 3);
        assert_eq!(counted("┌───┐        ┌───┐\n│ A ├──×12──►│ B │\n└───┘        └───┘"), 11);
    }

    #[test]
    fn a_count_on_a_line_with_two_heads_stands_for_both_and_without_a_head_for_none() {
        assert_eq!(counted("┌───┐        ┌───┐\n│ A │◄──×3──►│ B │\n└───┘        └───┘"), 4);
        assert_eq!(counted("┌───┐       ┌───┐\n│ A ├──×3───┤ B │\n└───┘       └───┘"), 0);
    }

    #[test]
    fn a_count_beside_a_line_stands_for_the_arrow_of_that_line() {
        assert_eq!(counted("┌───┐\n│ A │\n└─┬─┘\n  │ ×3\n  ▼\n┌───┐\n│ B │\n└───┘"), 2);
        assert_eq!(
            counted("   ┌─────┐\n   │  A  │\n   └─┬───┘\n  ×2 │ ▲ ×5\n     │ │ ×3\n     ▼ │\n   ┌───┴─┐\n   │  B  │\n   └─────┘"),
            3
        );
        assert_eq!(counted("┌───┐\n│ A ├──┐\n│   │  │ ×3\n│   │◄─┘\n└───┘"), 2);
    }

    #[test]
    fn a_count_after_the_text_of_its_line_stands_for_the_arrow_of_that_line() {
        assert_eq!(counted("┌───┐               ┌───┐\n│ A ├──go on ×2────►│ B │\n└───┘               └───┘"), 1);
        assert_eq!(counted(" ┌───┐\n │ A │\n └─┬─┘\n   │\n read ×3\n   ▼\n ┌───┐\n │ B │\n └───┘"), 2);
        assert_eq!(
            counted(
                "        ┌───┐\n        │ A │\n        └┬─┬┘\n read ×2 │ │ write\n         ▼ ▼\n        ┌───┐\n        │ B │\n        └───┘"
            ),
            1
        );
    }

    #[test]
    fn a_count_on_a_branch_of_a_trunk_leaves_out_the_other_branch() {
        assert_eq!(
            counted(
                "┌───┐        ┌───┐\n│ A ├─┬─────►│ B │\n└───┘ │      └───┘\n      │      ┌───┐\n      └──×2─►│ C │\n             └───┘"
            ),
            1
        );
    }

    #[test]
    fn a_line_leaving_a_shape_that_is_no_rectangle_leaves_a_source() {
        assert_eq!(counted("╱───╲         ┌───┐\n│ A ├─┬──────►│ B │\n╲───╱ └──×2──►│   │\n              └───┘"), 1);
    }

    #[test]
    fn a_text_in_a_box_or_in_a_label_is_no_count() {
        assert_eq!(counted("┌────┐    ┌───┐\n│ ×3 ├───►│ B │\n└────┘    └───┘"), 0);
        assert_eq!(counted("┌─────────┐    ┌───┐\n│ Page ×3 ├───►│ B │\n└─────────┘    └───┘"), 0);
        assert_eq!(counted("┌───┐          ┌───┐\n│ A ├──2×4 m──►│ B │\n└───┘          └───┘"), 0);
    }
}
