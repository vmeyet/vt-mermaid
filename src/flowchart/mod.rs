//! Flowcharts: read as mermaid reads them, then drawn as a graph.

mod diagram;
mod parse;
mod shape;

#[cfg(any(test, fuzzing))]
use crate::error::Error;
#[cfg(fuzzing)]
use crate::graph::Counts;

pub(crate) use diagram::read;

/// Reads `source` as [`read`] does, for the tests that start from a source.
#[cfg(test)]
pub(crate) fn read_source(source: &str) -> Result<crate::graph::diagram::Diagram, Error> {
    read(&crate::source::prepare(source), crate::settings::Styles::Drawn)
}

/// Draws `source` as [`render`](crate::render) does, long words broken.
#[cfg(test)]
pub(crate) fn render(source: &str, max_width: u16) -> Result<crate::graph::Drawing, Error> {
    crate::graph::render(&read_source(source)?, crate::settings::Settings::new(max_width))
}

/// Draws `source` as [`render`](crate::render) does, then measures the drawing.
#[cfg(test)]
pub(crate) fn measure(source: &str, max_width: u16) -> Result<crate::graph::measure::Measures, Error> {
    crate::graph::measured(&read_source(source)?, max_width)
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    let flowchart = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { nodes: flowchart.nodes.len() + flowchart.subgraphs.len(), edges: flowchart.edges.len() })
}

#[cfg(test)]
mod tests {
    use vt_canvas::{Canvas, GlyphSet};

    use super::*;
    use crate::Paint;
    use crate::error::{MAX_DECLARATIONS, MAX_NODE_CLASSES, MAX_SOURCE_BYTES};
    use crate::graph::measure::{emphasized, in_code, rows, violations_of};
    use crate::paint::{letter_at, painted};
    use crate::settings::{LongWords, Settings, Styles};
    use crate::source::listed;

    /// Wide enough for every spike flowchart: the comparison with mermaid-text judges the width.
    const WIDTH: u16 = 400;

    fn spike() -> Vec<(String, String)> {
        listed("tests/spike/flowcharts.txt")
    }

    #[test]
    fn spike_flowcharts_match_their_snapshots() {
        for (name, source) in spike() {
            let drawing = render(&source, WIDTH).unwrap();
            insta::assert_snapshot!(name, rows(&drawing.canvas).join("\n"));
        }
    }

    #[test]
    fn spike_flowcharts_keep_the_level_c_invariants() {
        assert_eq!(violations_of(spike(), WIDTH, read_source, render), [""; 0]);
    }

    #[test]
    fn decisions_leading_back_and_to_a_shared_reply_draw_no_edge_across_another_at_any_usual_width() {
        let source = include_str!("../../tests/spike/decisions.mmd");

        let crossings = [60, 80, 100, 120].map(|width| measure(source, width).unwrap().crossings);

        assert_eq!(crossings, [0; 4]);
    }

    #[test]
    fn collect_turn_draws_no_label_on_another_line_or_off_centre_at_any_usual_width() {
        let source = include_str!("../../tests/spike/collect-turn.mmd");

        let labels = [60, 80, 100, 120].map(|width| {
            let measures = measure(source, width).unwrap();
            (measures.labels_on_lines, measures.labels_off_centre)
        });

        assert_eq!(labels, [(0, 0); 4]);
    }

    #[test]
    fn collect_turn_draws_the_edges_into_reply_as_one_line_without_crossing_at_100_columns() {
        let measures = measure(include_str!("../../tests/spike/collect-turn.mmd"), 100).unwrap();

        assert_eq!((measures.parallel_runs, measures.crossings), (0, 1));
    }

    #[test]
    fn collect_turn_too_wide_for_its_ranks_whole_is_packed_rather_than_folded_into_a_tangle_at_80_columns() {
        let drawing = render(include_str!("../../tests/spike/collect-turn.mmd"), 80).unwrap();

        insta::assert_snapshot!(rows(&drawing.canvas).join("\n"));
    }

    #[test]
    fn showcase_matches_its_snapshot_at_110_columns() {
        insta::assert_snapshot!(rows(&render(include_str!("../../tests/spike/showcase.mmd"), 110).unwrap().canvas).join("\n"));
    }

    #[test]
    fn showcase_matches_its_snapshot_at_80_columns() {
        insta::assert_snapshot!(rows(&render(include_str!("../../tests/spike/showcase.mmd"), 80).unwrap().canvas).join("\n"));
    }

    #[test]
    fn showcase_keeps_a_free_cell_between_the_edges_leaving_a_side_at_100_columns_and_wider() {
        let crowded = [100, 110, 120].map(|width| measure(include_str!("../../tests/spike/showcase.mmd"), width).unwrap().crowded_exits);

        assert_eq!(crowded, [0; 3]);
    }

    #[test]
    fn decisions_keeps_a_free_column_between_its_merged_line_and_the_nodes_it_passes_at_100_columns() {
        assert_eq!(measure(include_str!("../../tests/spike/decisions.mmd"), 100).unwrap().beside_nodes, 0);
    }

    #[test]
    fn emphasis_markup_is_drawn_left_out_as_mermaid_renders_it() {
        let source = "flowchart LR\n  A[\"<b>Storage</b>\"] --> B[\"**Admin** *form*\"]\n  C[\"<i>x</i> <strong>y</strong>\"] -- <b>go</b> --> D[\"`**a *b* c** **x snake_case_word`\"]\n  E[\"<b>one<br>two</b> <b><i>both</i></b>\"]";

        insta::assert_snapshot!(rows(&render(source, 60).unwrap().canvas).join("\n"));
    }

    #[test]
    fn emphasis_markup_draws_its_text_bold_or_italic() {
        let source = "flowchart LR\n  A[\"<b>Storage</b>\"] -- <i>go</i> --> B[\"`**a *b* c** *x*`\"]\n  E[\"<b>one<br>two</b> <b><i>both</i></b>\"]";

        let expected = ["**Storage**", "*go*", "**a **", "***b***", "** c**", "*x*", "**one**", "**two**", "***both***"];
        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), expected);
    }

    #[test]
    fn font_awesome_icons_draw_as_their_symbols_in_nodes_edge_labels_and_group_titles() {
        let source = "flowchart LR\n  subgraph S [\"fa:fa-star top\"]\n    A[\"fa:fa-user <b>fas:fa-car</b> Car\"] -- fa:fa-check ok --> B[fab:fa-github Repo]\n  end\n  B -- fab:fa-twitter --> C";

        insta::assert_snapshot!(rows(&render(source, 60).unwrap().canvas).join("\n"));
    }

    #[test]
    fn emphasis_markup_leaves_code_tags_out_and_keeps_the_bold_around_them() {
        let source = "flowchart LR\n  A[\"<code>collect</code><br>the model reads\"] --> B[\"<b><code>x</code></b> y\"]";

        let drawing = render(source, 60).unwrap();

        insta::assert_snapshot!(rows(&drawing.canvas).join("\n"));
        assert_eq!(emphasized(&drawing.canvas), ["**x**"]);
    }

    #[test]
    fn emphasis_markup_strikes_through_or_underlines_its_text_in_nodes_and_edge_labels() {
        let source = "flowchart LR\n  A[\"<s>old</s> <u>new</u>\"] -- <del>no</del> --> B[\"<b><ins>both</ins></b>\"] --> C[\"`~~md~~`\"]";

        let drawing = render(source, 60).unwrap();

        insta::assert_snapshot!(rows(&drawing.canvas).join("\n"));
        assert_eq!(emphasized(&drawing.canvas), ["~~old~~", "<u>new</u>", "~~no~~", "<u>**both**</u>"]);
    }

    #[test]
    fn code_tags_draw_their_text_in_the_code_role_in_nodes_edge_labels_and_group_titles() {
        let source =
            "flowchart LR\n  subgraph S [\"<code>sg</code> title\"]\n    A[\"run <code>make all</code>\"] -- <code>go</code> --> B\n  end";

        let drawing = render(source, 60).unwrap();

        insta::assert_snapshot!(rows(&drawing.canvas).join("\n"));
        assert_eq!(in_code(&drawing.canvas), ["`sg`", "`make all`", "`go`"]);
    }

    #[test]
    fn a_group_title_draws_its_emphasis_between_its_spaces() {
        let source = "flowchart LR\n  subgraph S [\"<i>group</i> name\"]\n    A\n  end";

        assert_eq!(emphasized(&render(source, 60).unwrap().canvas), ["*group*"]);
    }

    #[test]
    fn a_cut_label_keeps_its_emphasis_up_to_the_ellipsis() {
        let source = "flowchart LR\n  A[\"<b>a-bold-word-far-too-long-for-one-line</b>\"]";
        let settings = Settings::new(80).long_words(LongWords::Cut);

        let drawing = crate::graph::render(&read_source(source).unwrap(), settings).unwrap();

        assert_eq!(emphasized(&drawing.canvas), ["**a-bold-word-far-too-long-for-**"]);
        assert!(rows(&drawing.canvas)[1].contains("long-for-⋯ │"));
    }

    /// Each row of `canvas` beside the URL each of its cells links to, a letter per URL in the order first met, `.` where
    /// there is none; then which URL each letter is.
    fn linked(canvas: &Canvas<Paint>) -> String {
        let mut urls: Vec<std::sync::Arc<str>> = Vec::new();
        let mut rows = Vec::new();
        for runs in canvas.rows(GlyphSet::Unicode) {
            let text: String = runs.iter().map(|run| run.text.as_str()).collect();
            let mut links = String::new();
            for run in &runs {
                let index = run.url.as_ref().map(|url| {
                    urls.iter().position(|known| known == url).unwrap_or_else(|| {
                        urls.push(std::sync::Arc::clone(url));
                        urls.len() - 1
                    })
                });
                links.extend(run.text.chars().map(|_| index.map_or('.', letter_at)));
            }
            rows.push(format!("{text} │ {links}"));
        }
        rows.extend(urls.iter().enumerate().map(|(index, url)| format!("{} {url}", letter_at(index))));
        rows.join("\n")
    }

    #[test]
    fn a_click_links_every_cell_of_its_nodes_drawn_rectangle_to_its_url() {
        let source = "flowchart LR\n  A --> B --> C\n  click A href \"https://a.example\" \"tip\" _blank\n  click B,C \"https://b.example\"\n  click C call back()";

        insta::assert_snapshot!(linked(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_diagram_without_a_click_links_no_cell() {
        let drawing = render("flowchart LR\n  A --> B\n  click A callback", 80).unwrap();

        assert!(drawing.canvas.rows(GlyphSet::Unicode).flatten().all(|run| run.url.is_none()));
    }

    #[test]
    fn a_link_at_the_length_limit_is_drawn() {
        let url = format!("https://{}", "a".repeat(crate::error::MAX_URL_BYTES - 8));
        let source = format!("flowchart LR\n  A\n  click A \"{url}\"");

        let drawing = render(&source, WIDTH).unwrap();

        assert!(drawing.canvas.rows(GlyphSet::Unicode).flatten().any(|run| run.url.as_deref() == Some(url.as_str())));
    }

    #[test]
    fn a_link_over_the_length_limit_is_refused() {
        let source = format!("flowchart LR\n  A\n  click A \"https://{}\"", "a".repeat(crate::error::MAX_URL_BYTES - 7));

        assert_eq!(crate::render(&source, WIDTH).err(), Some(Error::UrlTooLong { bytes: crate::error::MAX_URL_BYTES + 1 }));
    }

    #[test]
    fn a_source_at_the_length_limit_is_read() {
        let diagram = "flowchart LR\n  A --> B\n";
        let source = format!("{diagram}%%{}", " ".repeat(MAX_SOURCE_BYTES - diagram.len() - 2));

        assert_eq!(source.len(), MAX_SOURCE_BYTES);
        assert!(crate::render(&source, WIDTH).is_ok());
    }

    #[test]
    fn a_source_over_the_length_limit_is_refused() {
        let source = format!("flowchart LR\n  A --> B\n%%{}", " ".repeat(MAX_SOURCE_BYTES));

        assert!(matches!(crate::render(&source, WIDTH), Err(Error::TooLong { bytes }) if bytes == source.len()));
    }

    #[test]
    fn a_class_style_draws_its_stroke_heavy_in_its_colour_on_its_nodes_only() {
        let source = "flowchart LR\n  A([Slack sends an interaction]) --> B{Button click?}\n  B -- yes --> C[Click handler by action_id]\n  B -- no --> D[Modal handler by callback_id]\n  classDef added stroke:#2f9e44,stroke-width:4px\n  class D added";

        insta::assert_snapshot!(painted(&render(source, 100).unwrap().canvas));
    }

    #[test]
    fn a_class_style_draws_heavy_borders_in_its_colour_around_code_and_an_edge_label_leaving_them() {
        let source = "flowchart TD\n  a[\"<b><code>checkRecordAgain</code></b><br/>rules checked again\"] -->|\"rules pass\"| b[\"showRefreshedCard\"]\n  a --> c[\"Connect card\"]\n  classDef added stroke:#2f9e44,stroke-width:4px\n  class a,b added";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_class_style_draws_its_stroke_text_and_fill_on_its_node() {
        let source = "flowchart LR\n  Click --> Dropped:::gone\n  classDef gone fill:#ffc9c9,stroke:#e03131,color:#1a1a1a";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_trunk_two_edges_of_different_styles_share_takes_neither_colour() {
        let source = "flowchart LR\n  A --> B\n  A --> C\n  linkStyle 0 stroke:#00ff00,stroke-width:4px";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_filled_cylinder_keeps_its_fill_on_its_lid() {
        let source = "flowchart LR\n  A[(cyl<br>two)]\n  style A fill:#ff0000";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_node_style_draws_dashed_and_a_link_style_colours_its_edge() {
        let source =
            "flowchart LR\n  A -- go --> B\n  style A stroke:#e03131,stroke-dasharray:6 4\n  linkStyle 0 stroke:#2f9e44,color:#1971c2";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn a_filled_subgraph_style_draws_its_border_and_neither_its_fill_nor_its_title_s_colour() {
        let source = "flowchart LR\n  subgraph S [Late]\n    A\n  end\n  A --> B\n  classDef hot fill:#ffc9c9,stroke:#e03131,color:#1971c2,stroke-width:4px\n  class S hot";

        insta::assert_snapshot!(painted(&render(source, 80).unwrap().canvas));
    }

    #[test]
    fn styles_ignored_draw_as_the_source_without_them() {
        let unstyled = "flowchart LR\n  A --> B\n  B ==> C\n  subgraph S\n    D\n  end";
        let styles = "\n  classDef x fill:#ffc9c9,stroke:#e03131,stroke-width:4px\n  class A,C x\n  style B stroke-dasharray:6 4\n  linkStyle 0,1 stroke:#2f9e44\n  style S stroke-dasharray:6 4";
        let ignored = Settings::new(80).styles(Styles::Ignored);

        let drawn = |source: &str, settings| crate::render_with(source, settings).unwrap();

        let rows = |canvas: Canvas<Paint>| canvas.rows(GlyphSet::Unicode).collect::<Vec<_>>();
        assert_eq!(rows(drawn(&format!("{unstyled}{styles}"), ignored)), rows(drawn(unstyled, ignored)));
        assert_ne!(rows(drawn(&format!("{unstyled}{styles}"), Settings::new(80))), rows(drawn(unstyled, Settings::new(80))));
    }

    /// Each class is read once: read again for each time a node is given it, this took seconds and gigabytes.
    #[test]
    fn a_class_at_the_declaration_limit_given_to_a_node_up_to_the_node_class_limit_is_drawn() {
        let given = format!("  class {} x\n", vec!["A"; MAX_NODE_CLASSES].join(","));
        let class = format!("  classDef x {}\n", vec!["stroke:#e03131"; MAX_DECLARATIONS].join(","));
        let source = format!("flowchart LR\n  A --> B\n{given}{class}");

        assert!(source.len() <= MAX_SOURCE_BYTES);
        let drawn = render(&source, WIDTH).unwrap();
        assert!(drawn.canvas.rows(GlyphSet::Unicode).flatten().any(|run| run.role.colour.is_some()));
    }

    /// Found by fuzzing, written as mermaid reads them: each one failed an assertion mmdr's layout only checked in debug
    /// builds.
    #[test]
    fn sources_that_broke_the_layout_before_are_still_drawn() {
        let sources =
            ["graph TD\nsubgraph \"1.fir\"\na\n end\nsubgraph 2. second\nd\nend", "graph TD\nA;B;subgraph ol styl a brokken;cc\nend"];

        for source in sources {
            assert!(render(source, WIDTH).is_ok(), "{source:?}");
        }
    }

    /// Found by fuzzing: a subgraph opened again inside itself held itself, so it was never placed.
    #[test]
    fn a_subgraph_repeated_inside_itself_is_one_group() {
        let drawing = render("flowchart\nsubgraph Si\nsubgraph Si\nSi\nend\nend", WIDTH).unwrap();

        assert_eq!(drawing.groups.len(), 1);
        assert!(drawing.groups.iter().all(|group| group.width > 0 && group.height > 0), "{:?}", drawing.groups);
    }
}
