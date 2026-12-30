//! Reads a drawn outline back as a person does, from its rows alone: which text hangs under which.

use vt_canvas::text_width;

/// The marks a text hangs on: the line of its siblings turning to it, Unicode or ASCII.
const FORKS: [char; 3] = ['├', '└', '+'];
/// The marks of a line going on down, a fork to a sibling before included.
const LINES: [char; 4] = ['│', '|', '├', '+'];

/// A text read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Read {
    pub(crate) parent: Option<usize>,
    /// Its lines, joined by a space.
    pub(crate) text: String,
    /// The column it starts on, and its first and last rows.
    column: usize,
    first_row: usize,
    last_row: usize,
}

/// Every text of `rows`, in order, under the one the line it hangs on goes up to; panics on a line that is broken.
pub(crate) fn read(rows: &[String]) -> Vec<Read> {
    let cells: Vec<Vec<char>> = rows.iter().map(|row| cells(row)).collect();
    let mut texts: Vec<Read> = Vec::new();
    for (row, cells_of_row) in cells.iter().enumerate() {
        let (fork, last) = (fork(cells_of_row), texts.last_mut());
        match (fork, last) {
            (None, Some(last)) => {
                last.text = format!("{} {}", last.text, text_from(cells_of_row, last.column)).trim().to_owned();
                last.last_row = row;
            }
            (fork, _) => {
                let column = fork.map_or(0, |fork| start_after(cells_of_row, fork));
                let parent = fork.map(|fork| parent(&cells, &texts, row, fork));
                texts.push(Read { parent, text: text_from(cells_of_row, column), column, first_row: row, last_row: row });
            }
        }
    }
    texts
}

/// The path of each text of `rows` from the root, its names apart by `/`.
pub(crate) fn paths(rows: &[String]) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for text in read(rows) {
        paths.push(text.parent.map_or_else(|| text.text.clone(), |parent| format!("{}/{}", paths[parent], text.text)));
    }
    paths
}

/// A character for each column, a wide one followed by a zero.
fn cells(row: &str) -> Vec<char> {
    row.chars().flat_map(|char| std::iter::once(char).chain((1..text_width(&char.to_string())).map(|_| '\0'))).collect()
}

/// The column a row's text hangs on: a fork with only lines and blanks before it.
fn fork(row: &[char]) -> Option<usize> {
    let at = row.iter().position(|cell| !matches!(cell, ' ' | '│' | '|'))?;
    let turns = matches!(row.get(at + 1), Some(' ' | '─' | '-'));
    (FORKS.contains(&row[at]) && turns).then_some(at)
}

/// The column of the text hanging on the fork at `fork`: after its line and a blank.
fn start_after(row: &[char], fork: usize) -> usize {
    let line = row[fork + 1..].iter().take_while(|cell| matches!(cell, '─' | '-')).count();
    fork + 1 + line + 1
}

fn text_from(row: &[char], column: usize) -> String {
    row.iter().skip(column).filter(|cell| **cell != '\0').collect::<String>().trim().to_owned()
}

/// The text the line through the fork at `column` of `row` goes up to, cell by cell.
fn parent(cells: &[Vec<char>], texts: &[Read], row: usize, column: usize) -> usize {
    for above in (0..row).rev() {
        let owner = texts.iter().rposition(|text| text.column == column && (text.first_row..=text.last_row).contains(&above));
        if let Some(owner) = owner {
            return owner;
        }
        assert!(LINES.contains(&cells[above][column]), "the line up from row {row}, column {column} breaks at row {above}");
    }
    panic!("the line up from row {row}, column {column} reaches no text");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(drawn: &str) -> Vec<String> {
        drawn.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_text_hangs_under_the_one_its_line_goes_up_to() {
        assert_eq!(paths(&rows("a\n├── b\n│   c\n│   └── d\n└── d")), ["a", "a/b c", "a/b c/d", "a/d"]);
        assert_eq!(paths(&rows("a\n+ b\n| + c\n+ d")), ["a", "a/b", "a/b/c", "a/d"]);
    }

    #[test]
    #[should_panic(expected = "breaks at row 2")]
    fn a_broken_line_is_no_line() {
        paths(&rows("a\n├── b\n    c\n└── d"));
    }

    #[test]
    #[should_panic(expected = "breaks at row 1")]
    fn a_line_ends_at_its_last_text() {
        paths(&rows("a\n└── b\n└── c"));
    }
}
