//! Where each part of a git graph goes: a lane per branch and one commit after the other along the lanes, across
//! (`LR`), or down (`TB`) and up (`BT`) one commit per row as `git log --graph` draws them.
//!
//! A link runs along its parent's lane up to the slot before its commit, then across to the commit's lane: no commit
//! ever stands in that slot, so no link runs over a commit and none needs a search.

use vt_canvas::{LineKind, Point};

use super::diagram::{Commit, Diagram};
use super::parse::{CommitType, Direction};
use crate::Role;
use crate::cell::cell;
use crate::error::Error;
use crate::label::Label;
use crate::markup::Markup;

/// Columns a commit's slot takes across beyond its texts: two blank, then the one its links turn in.
const GAP: usize = 3;
/// Fewest columns ids and tags are cut to across before they are left out.
const MIN_TEXT: usize = 4;
/// Widest branch name in the gutter across once texts are cut.
const MAX_NAME: u16 = 20;
/// Columns between two lanes down.
const LANE: u16 = 3;
/// Rows between two commits down.
const ROW: u16 = 2;
/// Branches drawn before their colours start over: mermaid's `git0` to `git7`.
const COLOURS: u8 = 8;

/// A way to place a git graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// Lanes one under the other, commits left to right, their texts whole or cut.
    Across(Texts),
    /// Lanes side by side, a commit per row with its texts right of the lanes, upwards for `BT`.
    Down,
}

/// What a placement draws, each part where it goes; links to draw in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) width: u16,
    pub(super) height: u16,
    pub(super) commits: Vec<Mark>,
    pub(super) routes: Vec<Route>,
    pub(super) texts: Vec<Text>,
}

/// A commit's figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mark {
    pub(super) at: Point,
    pub(super) kind: CommitType,
    pub(super) role: Role,
}

/// Where a link from a parent to its commit goes, turning at the points between its ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Route {
    pub(super) points: [Point; 4],
    /// What each stretch from a point to the next is part of: along a lane its branch, from lane to lane the branch
    /// that starts or is merged.
    pub(super) roles: [Role; 3],
    pub(super) kind: LineKind,
}

/// A label's first line from `at`, cut to `width` columns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    pub(super) label: Label,
    pub(super) at: Point,
    pub(super) width: u16,
    pub(super) role: Role,
}

/// `diagram` placed in `form`, refused when wider than `max_width`.
pub(super) fn place(diagram: &Diagram, form: Form, max_width: u16) -> Result<Layout, Error> {
    match form {
        Form::Across(texts) => across(diagram, max_width, texts),
        Form::Down => down(diagram, max_width),
    }
}

/// How texts are drawn across.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Texts {
    Whole,
    /// Ids and tags to the most columns that fit, [`MIN_TEXT`] at least, and branch names to [`MAX_NAME`].
    Cut,
}

impl Texts {
    /// Most columns a branch name takes in the gutter.
    fn max_name(self) -> u16 {
        match self {
            Self::Whole => u16::MAX,
            Self::Cut => MAX_NAME,
        }
    }

    /// Fewest columns ids and tags are cut to when the widest is `widest` columns.
    fn min_text(self, widest: usize) -> usize {
        match self {
            Self::Whole => widest,
            Self::Cut => widest.min(MIN_TEXT),
        }
    }
}

/// Branch names in a gutter, each left of its lane; a commit's tags over it and its id under it. Each commit's slot is
/// as wide as its texts, cut as `texts` allows.
fn across(diagram: &Diagram, max_width: u16, texts: Texts) -> Result<Layout, Error> {
    let max_name = texts.max_name();
    let gutter = diagram.branches.iter().map(|name| usize::from(name.width.min(max_name)) + 2).max().unwrap_or(0);
    let widths: Vec<usize> = diagram.commits.iter().map(Commit::texts_width).collect();
    let widest = widths.iter().max().copied().unwrap_or(0);
    let min_text = texts.min_text(widest);
    let cut_to = (min_text..=widest.min(usize::from(max_width)))
        .rev()
        .find(|&width| gutter + span(&widths, width) <= usize::from(max_width))
        .unwrap_or(min_text);
    fitting(gutter + span(&widths, cut_to), max_width)?;
    let along = widths.iter().scan(0, |along, &width| {
        let at = *along;
        *along += width.min(cut_to) + GAP;
        Some(cell(at))
    });
    let grid = Grid { axis: Axis::Across, start: cell(gutter), along: along.collect(), lanes: rows(diagram) };
    let lanes = diagram.branches.iter().zip(&grid.lanes).enumerate();
    let names = lanes.map(|(branch, (name, &row))| Text::new(name, Point::new(0, row), max_name, role(branch)));
    let commits = commit_texts(diagram, &grid, cell(cut_to));
    grid.placed(diagram, names.chain(commits).collect()).within(max_width)
}

/// Columns commits take across when their texts are cut to `cut`: each slot as wide as its texts and [`GAP`], the
/// last only as wide as its texts.
fn span(widths: &[usize], cut: usize) -> usize {
    let Some((last, before)) = widths.split_last() else { return 0 };
    before.iter().map(|width| (*width).min(cut) + GAP).sum::<usize>() + (*last).min(cut).max(1)
}

/// Each commit's tags over it, the last nearest as mermaid stacks them, then its id under it, cut to `width` columns.
fn commit_texts(diagram: &Diagram, grid: &Grid, width: u16) -> Vec<Text> {
    let mut texts = Vec::new();
    for (index, commit) in diagram.commits.iter().enumerate() {
        let at = grid.commit(index, commit.branch);
        let top = at.y.saturating_sub(cell(commit.tags.len()));
        texts.extend((top..).zip(&commit.tags).map(|(y, tag)| Text::new(tag, Point::new(at.x, y), width, Role::Label)));
        texts.extend(commit.id.iter().map(|id| Text::new(id, Point::new(at.x, at.y + 1), width, Role::Label)));
    }
    texts
}

/// Each lane's row across: under the rows of the most tags a commit on it has, over a row for its ids, a row apart.
fn rows(diagram: &Diagram) -> Vec<u16> {
    let (mut tag_rows, mut id_rows) = (vec![0; diagram.branches.len()], vec![0; diagram.branches.len()]);
    for commit in &diagram.commits {
        tag_rows[commit.branch] = tag_rows[commit.branch].max(cell(commit.tags.len()));
        id_rows[commit.branch] = id_rows[commit.branch].max(u16::from(commit.id.is_some()));
    }
    let lanes = tag_rows.iter().zip(&id_rows);
    lanes
        .scan(0, |top: &mut u16, (&tag_rows, &id_rows)| {
            let row = top.saturating_add(tag_rows);
            *top = row.saturating_add(id_rows + 2);
            Some(row)
        })
        .collect()
}

/// A lane for each branch; the names of branches without commits first, each on a row of its own from its lane, then
/// right of the lanes each commit's id, its branch's name on its first, then its tags, cut to the width left.
fn down(diagram: &Diagram, max_width: u16) -> Result<Layout, Error> {
    let first = first_commits(diagram);
    let lanes = cell(diagram.branches.len());
    fitting(usize::from(lanes.saturating_sub(1)) * usize::from(LANE) + 1, max_width)?;
    let without_commits: Vec<usize> = first.iter().enumerate().filter(|(_, first)| first.is_none()).map(|(branch, _)| branch).collect();
    let start = if without_commits.is_empty() { 0 } else { cell(without_commits.len()) + 1 };
    let along = (0..diagram.commits.len()).map(|index| cell(index).saturating_mul(ROW));
    let columns = (0..lanes).map(|lane| lane * LANE);
    let grid = Grid { axis: Axis::Down, start, along: along.collect(), lanes: columns.collect() };
    let names = names_without_commits(diagram, &grid, &without_commits, max_width);
    let texts = (0..diagram.commits.len()).flat_map(|index| row_texts(diagram, &grid, &first, index, lanes * LANE, max_width));
    let layout = grid.placed(diagram, names.into_iter().chain(texts).collect());
    let layout = if diagram.direction == Direction::BottomTop { layout.upside_down() } else { layout };
    layout.within(max_width)
}

/// Each branch's first commit, none for a branch without commits.
fn first_commits(diagram: &Diagram) -> Vec<Option<usize>> {
    let mut first = vec![None; diagram.branches.len()];
    for (index, commit) in diagram.commits.iter().enumerate().rev() {
        first[commit.branch] = Some(index);
    }
    first
}

/// The names of `branches`, each on a row of its own from the top, from its lane, cut to the width left.
fn names_without_commits(diagram: &Diagram, grid: &Grid, branches: &[usize], max_width: u16) -> Vec<Text> {
    let named = (0..).zip(branches).map(|(row, &branch)| {
        let at = Point::new(grid.lanes[branch], row);
        Text::new(&branch_name(&diagram.branches[branch]), at, max_width.saturating_sub(at.x), role(branch))
    });
    named.collect()
}

/// The texts on commit `index`'s row from `left`: its id, its branch's name on the branch's first commit, then its tags,
/// each cut to the width left.
fn row_texts(diagram: &Diagram, grid: &Grid, first: &[Option<usize>], index: usize, left: u16, max_width: u16) -> Vec<Text> {
    let commit = &diagram.commits[index];
    let name = (first[commit.branch] == Some(index)).then(|| branch_name(&diagram.branches[commit.branch]));
    let ids = commit.id.iter().map(|id| (id, Role::Label));
    let tags = commit.tags.iter().map(|tag| (tag, Role::Label));
    let mut at = Point::new(left, grid.commit(index, commit.branch).y);
    let mut texts = Vec::new();
    for (label, role) in ids.chain(name.iter().map(|name| (name, role(commit.branch)))).chain(tags) {
        let room = max_width.saturating_sub(at.x);
        if room == 0 {
            break;
        }
        texts.push(Text::new(label, at, room, role));
        at.x = at.x.saturating_add(label.width + 1);
    }
    texts
}

/// How commits stand in a placement: each at its place `along` the lanes from `start`, each lane at its place across.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Grid {
    axis: Axis,
    start: u16,
    /// Each commit's cells after the first commit's.
    along: Vec<u16>,
    /// Each branch's row across, or its column down.
    lanes: Vec<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    Across,
    Down,
}

impl Grid {
    /// The cell `along` cells after the first commit's, on `branch`'s lane.
    fn at(&self, along: u16, branch: usize) -> Point {
        let lane = self.lanes[branch];
        match self.axis {
            Axis::Across => Point::new(self.start.saturating_add(along), lane),
            Axis::Down => Point::new(lane, self.start.saturating_add(along)),
        }
    }

    fn commit(&self, index: usize, branch: usize) -> Point {
        self.at(self.along[index], branch)
    }

    /// Every commit, every link and `texts`, as wide and as tall as they are; a cherry-pick's dashed links first, so the
    /// solid ones drawn after them keep a lane they share whole.
    fn placed(&self, diagram: &Diagram, texts: Vec<Text>) -> Layout {
        let commits = diagram.commits.iter().enumerate().map(|(index, commit)| Mark {
            at: self.commit(index, commit.branch),
            kind: commit.kind,
            role: role(commit.branch),
        });
        let routes = diagram.commits.iter().enumerate().flat_map(|(index, commit)| {
            commit.links.iter().map(move |link| {
                let parent = &diagram.commits[link.parent];
                let (from, to) = (self.along[link.parent], self.along[index]);
                let turn = to.saturating_sub(1);
                Route {
                    points: [
                        self.at(from, parent.branch),
                        self.at(turn, parent.branch),
                        self.at(turn, commit.branch),
                        self.at(to, commit.branch),
                    ],
                    roles: [parent.branch, if link.merges { parent.branch } else { commit.branch }, commit.branch].map(role),
                    kind: link.kind,
                }
            })
        });
        let mut routes: Vec<Route> = routes.collect();
        routes.sort_by_key(|route| route.kind != LineKind::Dashed);
        Layout { commits: commits.collect(), routes, texts, ..Layout::default() }.finished()
    }
}

impl Commit {
    /// Columns of its widest id or tag.
    fn texts_width(&self) -> usize {
        self.id.iter().chain(&self.tags).map(|text| usize::from(text.width)).max().unwrap_or(0)
    }
}

impl Layout {
    /// The same, as wide and as tall as its parts.
    fn finished(self) -> Self {
        let commits = self.commits.iter().map(|mark| mark.at);
        let routes = self.routes.iter().flat_map(|route| route.points);
        let texts = self.texts.iter().map(|text| Point::new((text.at.x + text.width).saturating_sub(1), text.at.y));
        let (width, height) =
            commits.chain(routes).chain(texts).fold((0, 0), |(width, height), at| (width.max(at.x + 1), height.max(at.y + 1)));
        Self { width, height, ..self }
    }

    /// The same turned upside down, each part on the row as far from the bottom as it was from the top.
    fn upside_down(self) -> Self {
        let height = self.height;
        let flip = |at: Point| Point::new(at.x, height - 1 - at.y);
        Self {
            commits: self.commits.into_iter().map(|mark| Mark { at: flip(mark.at), ..mark }).collect(),
            routes: self.routes.into_iter().map(|route| Route { points: route.points.map(flip), ..route }).collect(),
            texts: self.texts.into_iter().map(|text| Text { at: flip(text.at), ..text }).collect(),
            ..self
        }
    }

    /// The same, refused when wider than `max_width`.
    fn within(self, max_width: u16) -> Result<Self, Error> {
        fitting(usize::from(self.width), max_width).map(|()| self)
    }
}

impl Text {
    /// `label` from `at`, cut to `width` columns.
    fn new(label: &Label, at: Point, width: u16, role: Role) -> Self {
        Self { label: label.clone(), at, width: label.width.min(width), role }
    }
}

/// What a branch's line, commits and name are drawn for.
fn role(branch: usize) -> Role {
    Role::series(branch, COLOURS)
}

/// A branch's name as a commit names it down: `(name)`.
fn branch_name(name: &Label) -> Label {
    Label::as_written(&format!("({})", name.lines.join(" ")), Markup::None)
}

/// Refused when `width` is wider than `max_width`, before anything is placed.
fn fitting(width: usize, max_width: u16) -> Result<(), Error> {
    if width > usize::from(max_width) {
        return Err(Error::TooWide { width, max_width: usize::from(max_width) });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source;

    const ACROSS: Form = Form::Across(Texts::Whole);

    fn diagram(source: &str) -> Diagram {
        Diagram::read(&source::prepare(source)).unwrap()
    }

    fn names(layout: &Layout) -> Vec<(String, Point)> {
        shown(layout, |role| matches!(role, Role::Series(_)))
    }

    fn ids_and_tags(layout: &Layout) -> Vec<(String, Point)> {
        shown(layout, |role| role == Role::Label)
    }

    fn shown(layout: &Layout, keeps: impl Fn(Role) -> bool) -> Vec<(String, Point)> {
        let cut = |text: &Text| text.label.lines[0].chars().take(usize::from(text.width)).collect();
        layout.texts.iter().filter(|text| keeps(text.role)).map(|text| (cut(text), text.at)).collect()
    }

    #[test]
    fn a_link_turns_in_the_slot_before_its_commit_where_no_commit_stands() {
        let source = "gitGraph\n  commit\n  branch a\n  commit\n  checkout main\n  commit\n  merge a\n  commit";

        for form in [ACROSS, Form::Down] {
            let layout = place(&diagram(source), form, 80).unwrap();
            let turns: Vec<Point> = layout.routes.iter().flat_map(|route| [route.points[1], route.points[2]]).collect();
            assert!(turns.iter().all(|turn| layout.commits.iter().all(|commit| commit.at != *turn)), "{form:?}: {layout:#?}");
        }
    }

    #[test]
    fn lanes_follow_the_branches_order() {
        let layout = place(&diagram("gitGraph\n  branch a order: 2\n  commit\n  branch b order: 1\n  commit"), ACROSS, 80).unwrap();

        let rows: Vec<(String, u16)> = names(&layout).into_iter().map(|(name, at)| (name, at.y)).collect();
        assert_eq!(rows, [("main".to_owned(), 0), ("b".to_owned(), 2), ("a".to_owned(), 4)]);
        assert_eq!(layout.commits.iter().map(|commit| commit.at.y).collect::<Vec<_>>(), [4, 2]);
    }

    #[test]
    fn across_a_commit_stands_under_its_tags_the_last_nearest_and_over_its_id() {
        let layout = place(&diagram("gitGraph\n  commit id: \"a\" tag: \"t1\" tag: \"t2\""), ACROSS, 80).unwrap();

        assert_eq!(layout.commits[0].at, Point::new(6, 2));
        assert_eq!(
            ids_and_tags(&layout),
            [("[t1]".to_owned(), Point::new(6, 0)), ("[t2]".to_owned(), Point::new(6, 1)), ("a".to_owned(), Point::new(6, 3))]
        );
    }

    #[test]
    fn across_ids_are_whole_or_refused() {
        let source = "gitGraph\n  commit id: \"a long commit id\"\n  commit id: \"b\"";
        let at = |max_width| place(&diagram(source), ACROSS, max_width).map(|layout| ids_and_tags(&layout));

        assert_eq!(at(26).unwrap()[0].0, "a long commit id");
        assert_eq!(at(25), Err(Error::TooWide { width: 26, max_width: 25 }));
    }

    #[test]
    fn across_cut_ids_are_cut_to_the_columns_that_fit_down_to_four() {
        let source = "gitGraph\n  commit id: \"a long commit id\"\n  commit id: \"b\"";
        let at = |max_width| place(&diagram(source), Form::Across(Texts::Cut), max_width).map(|layout| ids_and_tags(&layout));

        assert_eq!(at(80).unwrap()[0].0, "a long commit id");
        assert_eq!(at(20).unwrap()[0].0, "a long com");
        assert_eq!(at(13), Err(Error::TooWide { width: 14, max_width: 13 }));
    }

    #[test]
    fn across_each_slot_is_as_wide_as_its_own_texts() {
        let layout = place(&diagram("gitGraph\n  commit id: \"long id\"\n  commit\n  commit id: \"b\""), ACROSS, 80).unwrap();

        assert_eq!(layout.commits.iter().map(|commit| commit.at.x).collect::<Vec<_>>(), [6, 16, 19]);
    }

    #[test]
    fn down_names_a_branch_on_its_first_commit_and_one_without_commits_on_a_row_of_its_own_from_its_lane() {
        let source = "gitGraph TB:\n  commit id: \"a\"\n  branch empty\n  checkout main\n  branch b\n  commit\n  commit";

        let layout = place(&diagram(source), Form::Down, 80).unwrap();

        assert_eq!(
            layout.commits.iter().map(|commit| commit.at).collect::<Vec<_>>(),
            [Point::new(0, 2), Point::new(6, 4), Point::new(6, 6)]
        );
        assert_eq!(
            names(&layout),
            [("(empty)".to_owned(), Point::new(3, 0)), ("(main)".to_owned(), Point::new(11, 2)), ("(b)".to_owned(), Point::new(9, 4))]
        );
    }
}
