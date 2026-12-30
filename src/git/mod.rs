//! Git graphs: a lane per branch, commits along the lanes in the order made, across, or down when that is too wide or
//! asked for.

mod diagram;
mod draw;
mod layout;
mod parse;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::{Error, first_fitting};
use crate::settings::Settings;
use crate::source::Prepared;
use diagram::Diagram;
use layout::{Form, Texts};
use parse::Direction;

/// Placements tried for an `LR` git graph: across with texts whole, then down, which cuts texts only past the width
/// left of its lanes, then across with texts cut.
const ACROSS: [Form; 3] = [Form::Across(Texts::Whole), Form::Down, Form::Across(Texts::Cut)];

/// Draws `prepared` in the first form that fits; a `TB` or `BT` git graph is only drawn down.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?;
    let forms: &[Form] = if diagram.direction == Direction::LeftRight { &ACROSS } else { &[Form::Down] };
    let layout = first_fitting(forms.iter().map(|&form| layout::place(&diagram, form, settings.max_width)), settings.max_width)?;
    draw::draw(&layout, diagram.title.as_deref(), settings)
}

/// How much a git graph holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Commits kept, at most [`MAX_COMMITS`](crate::MAX_COMMITS).
    pub commits: usize,
    /// Branches, `main` included, at most [`MAX_BRANCHES`](crate::MAX_BRANCHES).
    pub branches: usize,
}

/// Reads `source` within the limits `render` will draw.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    parse::parse(source, parse::Limits::DRAWN).map(|graph| Counts { commits: graph.commits.len(), branches: graph.branches.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::Role;
    use crate::error::{MAX_BRANCHES, MAX_COMMITS};
    use crate::source::{self, listed};

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    fn rows(source: &str, max_width: u16) -> Vec<String> {
        render(source, max_width).unwrap().lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_40_80_and_120_columns() {
        for (name, source) in listed("tests/git/diagrams.txt") {
            for width in [40, 80, 120] {
                insta::assert_snapshot!(format!("{name}@{width}"), rows(&source, width).join("\n"));
            }
        }
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let source = "gitGraph\n  commit id: \"init\"\n  branch dev\n  commit type: REVERSE\n  checkout main\n  commit type: HIGHLIGHT\n  \
                      merge dev tag: \"v1\"";

        insta::assert_snapshot!(render(source, 40).unwrap().lines(GlyphSet::Ascii).collect::<Vec<_>>().join("\n"));
    }

    /// `rows`, each over the number of the branch each of its cells is part of, `.` where there is none.
    fn branches(source: &str, max_width: u16) -> Vec<String> {
        let digit = |role| if let Role::Series(number) = role { number.to_string() } else { ".".to_owned() };
        let row = |runs: Vec<vt_canvas::Run<Paint>>| -> [String; 2] {
            let cells = |run: &vt_canvas::Run<Paint>| digit(run.role.role).repeat(run.text.chars().count());
            [runs.iter().map(|run| run.text.as_str()).collect(), runs.iter().map(cells).collect()]
        };
        render(source, max_width).unwrap().rows(GlyphSet::Unicode).flat_map(row).collect()
    }

    #[test]
    fn a_line_its_commits_and_its_name_are_part_of_their_branch_and_a_link_of_the_branch_it_starts_or_merges() {
        let source = "gitGraph\n  commit id: \"a\"\n  branch dev\n  commit tag: \"t\"\n  checkout main\n  commit\n  merge dev";

        insta::assert_snapshot!(branches(source, 80).join("\n"));
        insta::assert_snapshot!(branches(&source.replace("gitGraph", "gitGraph TB:"), 80).join("\n"));
    }

    #[test]
    fn a_cherry_pick_s_link_is_part_of_the_branch_it_goes_to() {
        let source = "gitGraph\n  commit\n  branch dev\n  commit id: \"x\"\n  checkout main\n  commit\n  cherry-pick id: \"x\"";

        insta::assert_snapshot!(branches(source, 80).join("\n"));
    }

    #[test]
    fn the_ninth_branch_takes_the_number_of_the_first() {
        let source: String = (1..9).map(|index| format!("  branch b{index}\n")).collect();

        let names = branches(&format!("gitGraph\n{source}"), 80);
        assert_eq!([&names[1], &names[29], &names[33]], ["0000", "77..", "00.."]);
    }

    /// Mermaid draws a git graph's texts as SVG text, which shows tags and Markdown as written.
    #[test]
    fn emphasis_markup_is_drawn_as_written() {
        let source = "gitGraph\n  title <b>Bold</b> **title**\n  commit id: \"<i>a</i>\" tag: \"`v1`\"";

        insta::assert_snapshot!(rows(source, 80).join("\n"));
    }

    /// Every corpus git graph mermaid accepts is drawn within the width.
    #[test]
    fn corpus_diagrams_are_drawn_within_40_and_80_columns() {
        for (name, source) in listed("corpus/git") {
            let Ok(canvas) = render(&source, 80) else { continue };
            let wide: Vec<String> = canvas.lines(GlyphSet::Unicode).collect();
            let narrow = rows(&source, 40);
            assert!(wide.iter().all(|row| vt_canvas::text_width(row) <= 80), "{name} at 80: {wide:#?}");
            assert!(narrow.iter().all(|row| vt_canvas::text_width(row) <= 40), "{name} at 40: {narrow:#?}");
        }
    }

    #[test]
    fn a_git_graph_without_commits_names_its_branches() {
        assert_eq!(rows("gitGraph\n  branch develop", 80), ["main   ", "       ", "develop"]);
    }

    #[test]
    fn a_git_graph_too_wide_across_is_drawn_down_one_commit_per_row() {
        let source = "gitGraph\n  commit id: \"init\"\n  branch dev\n  commit id: \"feat\"\n  checkout main\n  merge dev";

        assert_eq!(rows(source, 9), ["⬤     in⋯", "├──┐     ", "│  ⬤  fe⋯", "├──┘     ", "◉        "]);
    }

    #[test]
    fn a_git_graph_whose_texts_would_be_cut_across_is_drawn_down() {
        let source = "gitGraph\n  commit id: \"init\"\n  branch b\n  commit id: \"feature\"";

        assert_eq!(rows(source, 20)[1], "      init  │       ");
        assert_eq!(rows(source, 19), ["⬤     init (main)", "└──┐             ", "   ⬤  feature (b)"]);
    }

    #[test]
    fn a_git_graph_too_wide_down_and_across_with_texts_whole_is_drawn_across_with_texts_cut() {
        let branches: String = (1..10).map(|index| format!("  branch b{index}\n")).collect();
        let source = format!("gitGraph\n{branches}  commit id: \"a commit id of 26 columns.\"");

        assert_eq!(rows(&source, 20)[18..], ["b9    ⬤             ", "      a commit id o⋯"]);
    }

    #[test]
    fn a_tb_git_graph_without_commits_names_its_branches() {
        assert_eq!(rows("gitGraph TB:\n  branch develop", 80), ["(main)      ", "   (develop)"]);
    }

    #[test]
    fn a_bt_git_graph_is_drawn_up() {
        let source = "gitGraph BT:\n  commit id: \"a\"\n  commit id: \"b\"";

        assert_eq!(rows(source, 80), ["⬤  b       ", "│          ", "⬤  a (main)"]);
    }

    #[test]
    fn a_git_graph_narrower_than_its_lanes_is_refused_with_their_width() {
        let source = "gitGraph TB:\n  commit\n  branch a\n  commit\n  branch b\n  commit";

        assert_eq!(render(source, 6).err(), Some(Error::TooWide { width: 7, max_width: 6 }));
    }

    #[test]
    fn a_git_graph_at_the_commit_limit_is_drawn_down() {
        let source = format!("gitGraph\n{}", "  commit\n".repeat(MAX_COMMITS));

        assert_eq!(render(&source, 80).map(|canvas| canvas.height()), Ok(2 * u16::try_from(MAX_COMMITS).unwrap() - 1));
    }

    #[test]
    fn a_git_graph_at_the_branch_limit_is_drawn() {
        let branches: String = (1..MAX_BRANCHES).map(|index| format!("  branch b{index}\n  commit\n")).collect();

        assert!(render(&format!("gitGraph\n  commit\n{branches}"), 160).is_ok());
    }
}
