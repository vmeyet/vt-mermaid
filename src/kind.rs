//! Which diagram a source holds, as mermaid detects it from the word it opens with, and how that kind is drawn.

use vt_canvas::Canvas;

use crate::error::Error;
use crate::graph::Placed;
use crate::graph::diagram::Diagram;
use crate::settings::{Settings, Styles};
use crate::source::{self, Prepared};
use crate::{
    Paint, architecture, block, class, er, flowchart, gantt, git, graph, journey, mindmap, pie, requirement, sequence, state, timeline,
};

/// How a kind drawn here is drawn.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Kind {
    /// Read into a graph, then laid out, routed and drawn as every graph is.
    Graph(fn(&Prepared, Styles) -> Result<Diagram, Error>),
    /// Read and drawn the same, but mermaid draws no front matter's title over it.
    Untitled(fn(&Prepared, Styles) -> Result<Diagram, Error>),
    /// Read into a graph whose blocks stand where its source puts them, then routed and drawn as every graph is; mermaid draws
    /// no title over it.
    Placed(fn(&Prepared, Styles) -> Result<Placed, Error>),
    /// Drawn its own way, on a [`Titled`](crate::title::Titled) canvas.
    Own(fn(&Prepared, Settings) -> Result<Canvas<Paint>, Error>),
}

/// A word a source may open with, as a prefix of it, and the kind it names; none for a kind mermaid knows but not
/// drawn here.
#[derive(Debug, Clone, Copy)]
struct Header {
    word: &'static str,
    kind: Option<Kind>,
}

const fn drawn(word: &'static str, kind: Kind) -> Header {
    Header { word, kind: Some(kind) }
}

const fn not_drawn(word: &'static str) -> Header {
    Header { word, kind: None }
}

/// Every header mermaid 12.4.1 knows, in the order its detectors try them.
const HEADERS: [Header; 39] = [
    drawn("graph", Kind::Graph(flowchart::read)),
    drawn("flowchart", Kind::Graph(flowchart::read)),
    drawn("sequenceDiagram", Kind::Own(sequence::render_with)),
    drawn("stateDiagram", Kind::Graph(state::read)),
    drawn("classDiagram", Kind::Graph(class::read)),
    drawn("erDiagram", Kind::Graph(er::read)),
    drawn("journey", Kind::Own(journey::render_with)),
    drawn("gantt", Kind::Own(gantt::render_with)),
    drawn("pie", Kind::Own(pie::render_with)),
    not_drawn("quadrantChart"),
    drawn("requirementDiagram", Kind::Graph(requirement::read)),
    drawn("gitGraph", Kind::Own(git::render_with)),
    not_drawn("C4Context"),
    not_drawn("C4Container"),
    not_drawn("C4Component"),
    not_drawn("C4Dynamic"),
    not_drawn("C4Deployment"),
    drawn("mindmap", Kind::Own(mindmap::render_with)),
    drawn("timeline", Kind::Own(timeline::render_with)),
    not_drawn("zenuml"),
    not_drawn("sankey"),
    not_drawn("xychart"),
    drawn("block", Kind::Placed(block::read)),
    not_drawn("packet"),
    not_drawn("kanban"),
    drawn("architecture", Kind::Untitled(architecture::read)),
    not_drawn("radar"),
    not_drawn("treemap"),
    not_drawn("info"),
    not_drawn("swimlane"),
    not_drawn("venn"),
    not_drawn("ishikawa"),
    not_drawn("cynefin"),
    not_drawn("wardley"),
    not_drawn("agentflow"),
    not_drawn("eventmodeling"),
    not_drawn("treeView"),
    not_drawn("usecase"),
    not_drawn("railroad"),
];

/// The header `prepared` opens with, the first mermaid's detectors would find.
fn header_of(prepared: &Prepared) -> Option<&'static Header> {
    let text = source::from_header(&prepared.text);
    HEADERS.iter().find(|header| text.starts_with(header.word))
}

impl Kind {
    /// The kind of diagram `prepared` holds; refused when it holds none drawn here.
    pub(crate) fn of(prepared: &Prepared) -> Result<Self, Error> {
        match header_of(prepared) {
            Some(Header { kind: Some(kind), .. }) => Ok(*kind),
            Some(Header { kind: None, .. }) => Err(Error::Unsupported { kind: source::header(&prepared.text) }),
            None => Err(Error::Invalid { reason: "no diagram type matches the text".to_owned() }),
        }
    }

    /// Draws `prepared`, a diagram of this kind, as `settings` say.
    pub(crate) fn render(self, prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
        match self {
            Self::Graph(read) => {
                let diagram = Diagram { title: prepared.drawn_title(None), ..read(prepared, settings.styles)? };
                graph::render(&diagram, settings).map(|drawing| drawing.canvas)
            }
            Self::Untitled(read) => graph::render(&read(prepared, settings.styles)?, settings).map(|drawing| drawing.canvas),
            Self::Placed(read) => graph::render_placed(&read(prepared, settings.styles)?, settings).map(|drawing| drawing.canvas),
            Self::Own(render) => render(prepared, settings),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::Value;
    use vt_canvas::GlyphSet;

    use super::*;

    fn word(source: &str) -> Option<&'static str> {
        header_of(&source::prepare(source)).map(|header| header.word)
    }

    #[test]
    fn the_kind_is_read_after_the_front_matter_and_comments() {
        assert_eq!(word("---\ntitle: a\n---\n%% note\nsequenceDiagram\n  A->>B: hi"), Some("sequenceDiagram"));
        assert_eq!(word("  graph TD\n  A --> B"), Some("graph"));
        assert_eq!(word("%%%%{init: {}}%%\nsequenceDiagram\n  A->>B: hi"), Some("sequenceDiagram"));
    }

    #[test]
    fn a_diagram_of_another_kind_is_unsupported_and_text_without_a_header_invalid() {
        let of = |source: &str| Kind::of(&source::prepare(source)).map(|_| ());

        assert_eq!(of("info"), Err(Error::Unsupported { kind: "info".to_owned() }));
        assert_eq!(of("not a diagram"), Err(Error::Invalid { reason: "no diagram type matches the text".to_owned() }));
    }

    /// What a source holding a diagram of the kind `word` names says after its header.
    fn body(word: &str) -> &'static str {
        match word {
            "graph" | "flowchart" => " TD\n  a",
            "sequenceDiagram" => "\n  participant a",
            "stateDiagram" | "mindmap" => "\n  a",
            "classDiagram" => "\n  class a",
            "erDiagram" => "\n  a",
            "gantt" => "\n  excludes weekends\n  a : 2020-01-01, 1d",
            "requirementDiagram" => "\n  element a {\n  }",
            "gitGraph" => "\n  commit",
            "journey" => "\n  a: 5",
            "pie" => "\n  \"a\": 1",
            "timeline" => "\n  2002 : a",
            "block" => "\n  a",
            "architecture" => "-beta\n  service a",
            _ => panic!("no body for {word}: write one, so its title and steps are checked"),
        }
    }

    #[test]
    fn every_kind_draws_the_front_matter_s_title_but_the_two_mermaid_draws_without() {
        let titled = |word: &str| {
            let source = format!("---\ntitle: The title\n---\n{word}{}", body(word));
            let rows: Vec<String> = crate::render(&source, 80).unwrap().lines(GlyphSet::Unicode).collect();
            rows[0].contains("The title") && rows[1].trim().is_empty()
        };
        let drawn = HEADERS.iter().filter(|header| header.kind.is_some()).map(|header| header.word);

        assert_eq!(drawn.filter(|word| !titled(word)).collect::<Vec<_>>(), ["block", "architecture"]);
    }

    /// A kind whose work grows without a limit of its own takes steps, so it is refused when it gets none.
    #[test]
    fn every_kind_takes_its_steps_from_the_settings_but_those_whose_own_limits_bound_their_work() {
        let drawn_without_steps = |word: &str| {
            let drawn = crate::render_with(&format!("{word}{}", body(word)), Settings::new(80).max_steps(0));
            !matches!(drawn, Err(Error::TooComplex))
        };
        let drawn = HEADERS.iter().filter(|header| header.kind.is_some()).map(|header| header.word);

        assert_eq!(
            drawn.filter(|word| drawn_without_steps(word)).collect::<Vec<_>>(),
            ["sequenceDiagram", "journey", "pie", "gitGraph", "mindmap", "timeline"]
        );
    }

    /// Every kind mermaid accepts in the corpus but those drawn here is told apart from text that is no diagram; only a
    /// radar chart whose front matter closes less indented than it opens, which mermaid's radar parser reads past and
    /// the shared preparation does not, is left out.
    #[test]
    fn every_corpus_diagram_mermaid_accepts_of_a_kind_not_drawn_is_unsupported() {
        let drawn = [
            "flowchart-v2",
            "flowchart-elk",
            "sequence",
            "stateDiagram",
            "classDiagram",
            "er",
            "block",
            "architecture",
            "timeline",
            "gitGraph",
            "gantt",
            "requirement",
            "mindmap",
            "journey",
            "pie",
        ];
        let unfenced = "radar/e2e--platform-dev-diagrams-knsv-knsv2-03-radar.mmd";
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let oracle: Value = serde_json::from_str(&fs::read_to_string(root.join("oracle/results/parse.json")).unwrap()).unwrap();

        let mut found = Vec::new();
        for (path, verdict) in oracle["cases"].as_object().unwrap() {
            let kind = verdict["kind"].as_str().unwrap_or_default();
            if verdict["accepted"] != true || drawn.contains(&kind) || path == unfenced {
                continue;
            }
            let prepared = source::prepare(&fs::read_to_string(root.join("corpus").join(path)).unwrap());
            if !matches!(Kind::of(&prepared), Err(Error::Unsupported { .. })) {
                found.push(path.clone());
            }
        }

        assert_eq!(found, [""; 0]);
    }
}
