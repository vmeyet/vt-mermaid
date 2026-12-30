//! A tree drawn as an outline: its root, then each text on lines of its own under its parent's, siblings in order down
//! one line from their parent, `├──` at each and `└──` at the last.

mod layout;
#[cfg(test)]
pub(crate) mod reader;

use vt_canvas::{Canvas, LineKind, Point};

use crate::error::{Error, first_fitting};
use crate::markup::Markup;
use crate::settings::Settings;
use crate::title::Titled;
use crate::{Paint, Role};
use layout::{Fit, Layout};

/// Widest line of a text, however wide the drawing may be: a longer one is hard to read.
const MAX_COLUMNS: u16 = 80;

/// A tree of texts, its title over it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Outline {
    pub(crate) title: Option<String>,
    /// Each after its parent, siblings in order; a text without a parent is a root.
    pub(crate) items: Vec<Item>,
    /// The markup the items' texts are written in.
    pub(crate) markup: Markup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    /// Where its parent is among the items, always before it.
    pub(crate) parent: Option<usize>,
    pub(crate) text: String,
    /// The branch it is part of, drawn on its lines and on the name the branch starts with; none for a root.
    pub(crate) branch: Option<Role>,
}

/// Draws `outline` in the first fit no wider than the settings allow: words kept whole, then broken over lines, each
/// with long connectors, then with short ones.
pub(crate) fn render(outline: &Outline, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let max_width = settings.max_width;
    let layout = first_fitting(Fit::ALL.into_iter().map(|fit| Layout::new(outline, fit, settings)), max_width)?;
    let Titled { mut canvas, top } = Titled::new(outline.title.as_deref(), layout.width, layout.height, settings)?;
    draw(&mut canvas, &layout, top);
    Ok(canvas)
}

/// Draws the lines of `layout`, `top` rows down, then its texts over them.
fn draw(canvas: &mut Canvas<Paint>, layout: &Layout, top: u16) {
    for trunk in &layout.trunks {
        canvas.vertical(trunk.x, trunk.from_y + top, trunk.to_y + top, LineKind::Light, trunk.role.into());
    }
    for branch in &layout.branches {
        canvas.horizontal(branch.y + top, branch.from_x, branch.to_x, LineKind::Light, branch.role.into());
        canvas.text(Point::new(branch.to_x, branch.y + top), " ", Paint::default());
    }
    for text in &layout.texts {
        for (y, line) in (text.at.y + top..).zip(text.label.styled_lines()) {
            line.write(canvas, Point::new(text.at.x, y), text.label.width, text.role.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::reader::paths;
    use super::*;
    use crate::error::MAX_CELLS;
    use crate::settings::LongWords;

    /// An outline of `items`, each a text and where its parent is.
    fn outline(items: &[(Option<usize>, &str)]) -> Outline {
        let items = items.iter().map(|&(parent, text)| Item { parent, text: text.to_owned(), branch: None }).collect();
        Outline { title: None, items, markup: Markup::None }
    }

    fn tree() -> Outline {
        outline(&[(None, "Plan"), (Some(0), "Build"), (Some(1), "Cost"), (Some(0), "Run"), (Some(3), "Cost"), (Some(3), "Staff")])
    }

    fn drawn(outline: &Outline, max_width: u16) -> Result<Vec<String>, Error> {
        render(outline, Settings::new(max_width)).map(|canvas| canvas.lines(GlyphSet::Unicode).collect())
    }

    #[test]
    fn siblings_hang_in_order_on_one_line_down_from_their_parent() {
        let rows = drawn(&tree(), 80).unwrap();

        assert_eq!(rows, ["Plan         ", "├── Build    ", "│   └── Cost ", "└── Run      ", "    ├── Cost ", "    └── Staff"]);
    }

    #[test]
    fn a_reader_tells_the_path_of_each_text_two_of_one_name_included() {
        let expected = ["Plan", "Plan/Build", "Plan/Build/Cost", "Plan/Run", "Plan/Run/Cost", "Plan/Run/Staff"];

        for glyphs in [GlyphSet::Unicode, GlyphSet::Ascii] {
            let rows: Vec<String> = render(&tree(), Settings::new(80)).unwrap().lines(glyphs).collect();
            assert_eq!(paths(&rows), expected, "{rows:#?}");
        }
    }

    #[test]
    fn a_text_under_another_parent_reads_as_another_path() {
        let mut moved = tree();
        moved.items[2].parent = Some(0);

        assert_ne!(paths(&drawn(&moved, 80).unwrap()), paths(&drawn(&tree(), 80).unwrap()));
    }

    #[test]
    fn a_wrapped_text_keeps_the_lines_passing_it_unbroken() {
        let wrapped =
            outline(&[(None, "a root of words"), (Some(0), "one two three four"), (Some(1), "five six seven"), (Some(0), "last")]);

        let rows = drawn(&wrapped, 16).unwrap();

        assert_eq!(
            rows,
            ["a root of words ", "├── one two     ", "│   three four  ", "│   └── five six", "│       seven   ", "└── last        ",]
        );
    }

    #[test]
    fn connectors_get_short_before_a_word_is_broken() {
        let deep = outline(&[(None, "a"), (Some(0), "b"), (Some(1), "Notification")]);

        assert_eq!(drawn(&deep, 20).unwrap()[2], "    └── Notification");
        assert_eq!(drawn(&deep, 16).unwrap()[2], "  └ Notification");
        assert_eq!(drawn(&deep, 19).unwrap()[2], "  └ Notification");
        assert_eq!(drawn(&deep, 15).unwrap(), ["a              ", "└ b            ", "  └ Notificatio", "    n          "]);
    }

    #[test]
    fn a_text_without_room_for_ten_columns_or_its_longest_word_is_too_wide() {
        let deep = outline(&[(None, "a"), (Some(0), "b"), (Some(1), "Notification")]);
        let short = outline(&[(None, "a"), (Some(0), "b"), (Some(1), "c d")]);

        assert_eq!(drawn(&deep, 13), Err(Error::TooWide { width: 14, max_width: 13 }));
        assert!(drawn(&deep, 14).is_ok());
        assert_eq!(drawn(&short, 4), Err(Error::TooWide { width: 5, max_width: 4 }));
        assert_eq!(drawn(&short, 5).unwrap(), ["a    ", "└ b  ", "  └ c", "    d"]);
    }

    /// Two words `columns` wide together.
    fn two_words(columns: usize) -> String {
        format!("{} {}", "a".repeat(30), "b".repeat(columns - 31))
    }

    #[test]
    fn a_text_is_80_columns_at_most_however_wide_the_drawing_may_be() {
        let under_a_root = |text: &str| drawn(&outline(&[(None, "root"), (Some(0), text)]), 1_000).unwrap();

        assert_eq!(under_a_root(&two_words(80))[1..], [format!("└── {}", two_words(80))]);
        assert_eq!(under_a_root(&two_words(81))[1..], [format!("└── {:50}", "a".repeat(30)), format!("    {}", "b".repeat(50))]);
    }

    #[test]
    fn a_title_is_80_columns_at_most_however_wide_the_drawing_may_be() {
        let title_rows = |title: String| drawn(&Outline { title: Some(title), ..outline(&[]) }, 1_000).unwrap().len();

        assert_eq!((title_rows(two_words(80)), title_rows(two_words(81))), (1, 2));
    }

    #[test]
    fn a_drawing_narrower_than_a_text_may_be_wraps_it_to_its_own_width() {
        let child = outline(&[(None, "root"), (Some(0), &two_words(60))]);

        assert_eq!(drawn(&child, 64).unwrap().len(), 2);
        assert_eq!(drawn(&child, 63).unwrap()[1..], [format!("└── {}", "a".repeat(30)), format!("    {} ", "b".repeat(29))]);
    }

    #[test]
    fn a_long_word_is_cut_only_where_the_settings_ask_so() {
        let long = outline(&[(None, "a"), (Some(0), "Supercalifragilisticexpialidocious")]);

        let cut = render(&long, Settings::new(20).long_words(LongWords::Cut)).unwrap();

        assert_eq!(cut.lines(GlyphSet::Unicode).nth(1).unwrap(), "└── Supercalifragil⋯");
        assert_eq!(drawn(&long, 20).unwrap()[1..], ["└── Supercalifragili", "    sticexpialidocio", "    us              "]);
    }

    #[test]
    fn a_title_stands_over_the_outline_wrapped_and_never_cut() {
        let titled = Outline { title: Some("The plan for next year".to_owned()), ..tree() };

        assert_eq!(drawn(&titled, 13).unwrap()[..4], ["The plan for ", "  next year  ", "             ", "Plan         "]);
    }

    #[test]
    fn an_outline_of_nothing_is_an_empty_canvas() {
        assert_eq!(drawn(&outline(&[]), 80), Ok(Vec::new()));
    }

    #[test]
    fn texts_take_the_label_role_and_lines_the_edge_role() {
        let canvas = render(&tree(), Settings::new(80)).unwrap();
        let build: Vec<(String, Role)> =
            canvas.rows(GlyphSet::Unicode).nth(1).unwrap().into_iter().map(|run| (run.text, run.role.role)).collect();

        assert_eq!(
            build,
            [
                ("├──".to_owned(), Role::Edge),
                (" ".to_owned(), Role::Plain),
                ("Build".to_owned(), Role::Label),
                ("    ".to_owned(), Role::Plain)
            ]
        );
    }

    #[test]
    fn a_branch_takes_its_role_on_its_lines_and_on_the_name_it_starts_with_and_leaves_the_line_of_its_siblings() {
        let mut coloured = tree();
        for (item, branch) in coloured.items.iter_mut().zip([None, Some(0), Some(0), Some(1), Some(1), Some(1)]) {
            item.branch = branch.map(Role::Series);
        }

        let canvas = render(&coloured, Settings::new(80)).unwrap();

        let drawn = |run: vt_canvas::Run<Paint>| (run.role.role != Role::Plain).then_some((run.text, run.role.role));
        let rows: Vec<Vec<(String, Role)>> =
            canvas.rows(GlyphSet::Unicode).map(|row| row.into_iter().filter_map(drawn).collect()).collect();
        let expected: [&[(&str, Role)]; 6] = [
            &[("Plan", Role::Label)],
            &[("├", Role::Edge), ("──", Role::Series(0)), ("Build", Role::Series(0))],
            &[("│", Role::Edge), ("└──", Role::Series(0)), ("Cost", Role::Label)],
            &[("└──", Role::Series(1)), ("Run", Role::Series(1))],
            &[("├──", Role::Series(1)), ("Cost", Role::Label)],
            &[("└──", Role::Series(1)), ("Staff", Role::Label)],
        ];
        assert_eq!(rows, expected.map(|row| row.iter().map(|&(text, role)| (text.to_owned(), role)).collect::<Vec<_>>()));
    }

    #[test]
    fn a_drawing_over_the_canvas_cells_is_too_large() {
        let line = "word ".repeat(12);
        let tall = outline(&[(None, &vec![line.trim_end(); 20_000].join("<br>"))]);

        assert_eq!(drawn(&tall, 80), Err(Error::TooLarge { width: 59, height: 20_000, max_cells: MAX_CELLS }));
    }
}
