//! The diagram kinds on the board: what each is called, and how its drawings are read.

use crate::lines::ARROWS;
use crate::words::without_markup;

/// The diagram kinds on the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Flowchart,
    Sequence,
    State,
    Class,
    Er,
    Block,
    Architecture,
    Requirement,
    Mindmap,
    Journey,
    Timeline,
    Git,
    Gantt,
    Pie,
}

impl Kind {
    pub(crate) const ALL: [Self; 14] = [
        Self::Flowchart,
        Self::Sequence,
        Self::State,
        Self::Class,
        Self::Er,
        Self::Block,
        Self::Architecture,
        Self::Requirement,
        Self::Mindmap,
        Self::Journey,
        Self::Timeline,
        Self::Git,
        Self::Gantt,
        Self::Pie,
    ];

    /// Its folder under `corpus/` and its oracle file's name.
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Flowchart => "flowchart",
            Self::Sequence => "sequence",
            Self::State => "state",
            Self::Class => "class",
            Self::Er => "er",
            Self::Block => "block",
            Self::Architecture => "architecture",
            Self::Requirement => "requirement",
            Self::Mindmap => "mindmap",
            Self::Journey => "journey",
            Self::Timeline => "timeline",
            Self::Git => "git",
            Self::Gantt => "gantt",
            Self::Pie => "pie",
        }
    }

    /// What one input is called on the board.
    pub(crate) fn noun(self) -> &'static str {
        match self {
            Self::Flowchart => "flowchart",
            Self::Sequence => "sequence diagram",
            Self::State => "state diagram",
            Self::Class => "class diagram",
            Self::Er => "ER diagram",
            Self::Block => "block diagram",
            Self::Architecture => "architecture diagram",
            Self::Requirement => "requirement diagram",
            Self::Mindmap => "mindmap",
            Self::Journey => "user journey",
            Self::Timeline => "timeline",
            Self::Git => "git graph",
            Self::Gantt => "gantt chart",
            Self::Pie => "pie chart",
        }
    }

    /// The kind measured without `--kind`; flowcharts were there first, so their files keep the names without a kind.
    pub(crate) const DEFAULT: Self = Self::Flowchart;

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.name() == name)
    }

    /// Its column and section title on the comparison page.
    pub(crate) fn heading(self) -> &'static str {
        match self {
            Self::Flowchart => "Flowchart",
            Self::Sequence => "Sequence",
            Self::State => "State",
            Self::Class => "Class",
            Self::Er => "ER",
            Self::Block => "Block",
            Self::Architecture => "Architecture",
            Self::Requirement => "Requirement",
            Self::Mindmap => "Mindmap",
            Self::Journey => "Journey",
            Self::Timeline => "Timeline",
            Self::Git => "Git graph",
            Self::Gantt => "Gantt",
            Self::Pie => "Pie",
        }
    }

    pub(crate) fn is_default(self) -> bool {
        self == Self::DEFAULT
    }

    /// Its folder under `scoreboard/results/`: the default kind's is `results/` itself.
    pub(crate) fn results(self) -> &'static str {
        if self.is_default() { "" } else { self.name() }
    }

    pub(crate) fn heads(self) -> Heads {
        match self {
            Self::Flowchart | Self::State | Self::Architecture | Self::Requirement => Heads::Arrows,
            Self::Block => Heads::BlockArrows,
            Self::Sequence => Heads::Messages,
            Self::Class => Heads::Class,
            Self::Er | Self::Mindmap | Self::Journey | Self::Timeline | Self::Git | Self::Gantt | Self::Pie => Heads::Uncounted,
        }
    }

    /// Whether vt-mermaid measures its drawings of this kind exactly, from their geometry.
    pub(crate) fn measured(self) -> bool {
        match self {
            Self::Flowchart | Self::State | Self::Class | Self::Er | Self::Block | Self::Architecture | Self::Requirement => true,
            Self::Sequence | Self::Mindmap | Self::Journey | Self::Timeline | Self::Git | Self::Gantt | Self::Pie => false,
        }
    }

    /// Whether mermaid draws the front matter's title over this kind.
    pub(crate) fn titled(self) -> bool {
        match self {
            Self::Block | Self::Architecture => false,
            Self::Flowchart
            | Self::Sequence
            | Self::State
            | Self::Class
            | Self::Er
            | Self::Requirement
            | Self::Mindmap
            | Self::Journey
            | Self::Timeline
            | Self::Git
            | Self::Gantt
            | Self::Pie => true,
        }
    }

    /// How its crossings are counted: in an ER diagram a crow's foot draws its bars as `┼` across a line, a sequence
    /// diagram's messages are all level, a mindmap is a tree, whose branches never need to cross, and a user
    /// journey, a timeline, a gantt chart or a pie chart has no edges to cross.
    pub(crate) fn crossings(self) -> Crossings {
        match self {
            Self::Flowchart | Self::State | Self::Class | Self::Block | Self::Architecture | Self::Requirement | Self::Git => {
                Crossings::Glyphs
            }
            Self::Er => Crossings::JoinedAllRound,
            Self::Sequence | Self::Mindmap | Self::Journey | Self::Timeline | Self::Gantt | Self::Pie => Crossings::Uncounted,
        }
    }

    /// A drawing's text with its markup gone; in a class diagram `<` and `>` hold a generic's type, in a requirement
    /// diagram the type of a box or a relation, so they are spaces, as the oracle's `~` are.
    pub(crate) fn shown(self, drawing: &str) -> String {
        match self {
            Self::Class | Self::Requirement => without_markup(&drawing.replace(['<', '>'], " ")),
            _ => without_markup(drawing),
        }
    }
}

/// How a kind's crossings are read from a drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Crossings {
    /// Every `┼`-like glyph but those where a trunk parts or gathers.
    Glyphs,
    /// Only a `┼` lines join on its four sides.
    JoinedAllRound,
    /// None: no two edges of the kind can cross, so a `┼` is where two parts of the drawing meet, such as a lifeline and
    /// the frame of a loop.
    Uncounted,
}

/// Which glyphs end a line on a head, in any tool's drawing of a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heads {
    Arrows,
    /// Arrowheads but those a block arrow draws in its own sides, pointing out: no edge ends there.
    BlockArrows,
    /// Arrowheads, the half heads of half arrows and the `)` of an async message; no two messages share one.
    Messages,
    /// Arrowheads, then the triangles and diamonds class relations end on.
    Class,
    /// None: every tool draws an ER diagram's crow's foot its own way, a user journey, a timeline, a gantt chart
    /// or a pie chart has no edge, and mermaid draws a mindmap's branches and a git graph's links without a head.
    Uncounted,
}

impl Heads {
    pub(crate) fn glyphs(self) -> &'static str {
        match self {
            Self::Arrows | Self::BlockArrows => ARROWS,
            Self::Messages => "►▶▸▷→◄◀◂◁←▲▴△↑▼▾▽↓⇀⇁↼↽",
            Self::Class => "►▶▸▷→◄◀◂◁←▲▴△↑▼▾▽↓▵▹▻▿◃◅⬥⬦◆◇♦♢◊",
            Self::Uncounted => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::words;

    const README: &str = include_str!("README.md");

    fn kinds_but_default() -> impl Iterator<Item = Kind> {
        Kind::ALL.into_iter().filter(|kind| !kind.is_default())
    }

    #[test]
    fn the_readme_has_a_row_per_kind_in_what_each_kind_counts() {
        for kind in Kind::ALL {
            let row = format!("| {} | [`{}.json`]", kind.heading(), kind.name());
            assert!(README.contains(&row), "no row starting {row}");
        }
    }

    #[test]
    fn the_readme_lists_every_kind_but_the_default_under_the_kind_option() {
        let option = README.lines().find(|line| line.starts_with("| `--kind <kind>`")).unwrap();
        for kind in kinds_but_default() {
            assert!(option.contains(&format!("`{}`", kind.name())), "--kind lists no {}", kind.name());
        }
    }

    #[test]
    fn the_readme_links_the_summary_of_every_kind_but_the_default() {
        for kind in kinds_but_default() {
            let link = format!("[`{}`](results/{}/summary.md)", kind.name(), kind.results());
            assert!(README.contains(&link), "no link {link}");
        }
    }

    #[test]
    fn a_requirement_drawing_keeps_the_types_written_between_angle_brackets() {
        assert_eq!(words(&Kind::Requirement.shown("<<contains>> <<Design Constraint>>")), ["contains", "Design", "Constraint"]);
    }
}
