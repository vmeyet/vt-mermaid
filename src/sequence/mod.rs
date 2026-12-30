//! Sequence diagrams: participants side by side, what happens between them from top to bottom.

mod backdrop;
mod diagram;
mod draw;
mod layout;
mod parse;

use vt_canvas::Canvas;

use crate::Paint;
use crate::error::{Error, first_fitting};
use crate::label::Wrap;
use crate::settings::Settings;
use crate::source::Prepared;
use diagram::Diagram;
use layout::{Fit, LOOSE, PADDED, SNUG, TIGHT};

/// Widths labels wrap to at spaces, from not at all to narrow, tried in turn until the drawing fits.
const WRAPS: [usize; 12] = [usize::MAX, 60, 48, 40, 32, 26, 20, 16, 12, 10, 8, 6];
/// Widths labels wrap to when a word wider is broken or cut, column by column so no more is cut than needs be.
const CUTS: std::ops::RangeInclusive<usize> = 6..=30;

/// Draws `source` in the first form that fits: labels as written, then wrapped narrower and narrower at spaces, then
/// the same with heads closer together, then with no space inside the heads around their names, then with words
/// wider than the lines broken or cut as `settings` say.
pub(crate) fn render_with(prepared: &Prepared, settings: Settings) -> Result<Canvas<Paint>, Error> {
    let diagram = Diagram::read(prepared)?.styled(settings.styles);
    let max_width = settings.max_width;
    let wraps = |gap, padding| WRAPS.map(move |columns| Fit { wrap: Wrap::to(columns, settings.long_words), gap, padding });
    let cut = CUTS.rev().map(|columns| Fit { wrap: Wrap::to(columns, settings.long_words).tight(), gap: TIGHT, padding: SNUG });
    let fits = wraps(LOOSE, PADDED).into_iter().chain(wraps(TIGHT, PADDED)).chain(wraps(TIGHT, SNUG)).chain(cut);
    first_fitting(fits.map(|fit| draw::draw(&layout::place(&diagram, fit), diagram.title.as_deref(), settings)), max_width)
}

/// How much a sequence diagram holds once read.
#[cfg(fuzzing)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    /// Participants.
    pub participants: usize,
    /// Messages, notes, activations and the starts, sections and ends of blocks.
    pub messages: usize,
}

/// Reads `source` within the limits `render` draws.
#[cfg(fuzzing)]
pub fn counts(source: &str) -> Result<Counts, Error> {
    let sequence = parse::parse(source, parse::Limits::DRAWN)?;
    Ok(Counts { participants: sequence.participants.len(), messages: sequence.items.len() })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use vt_canvas::GlyphSet;

    use super::*;
    use crate::paint::painted;
    use crate::settings::{LongWords, Styles};
    use crate::source::{self, listed};

    fn rows(canvas: &Canvas<Paint>, glyphs: GlyphSet) -> Vec<String> {
        canvas.lines(glyphs).collect()
    }

    fn render(source: &str, max_width: u16) -> Result<Canvas<Paint>, Error> {
        render_with(&source::prepare(source), Settings::new(max_width))
    }

    #[test]
    fn listed_diagrams_match_their_snapshots_at_100_columns() {
        for (name, source) in listed("tests/sequence/diagrams.txt") {
            insta::assert_snapshot!(name, rows(&render(&source, 100).unwrap(), GlyphSet::Unicode).join("\n"));
        }
    }

    #[test]
    fn the_last_title_a_statement_writes_is_drawn_else_the_front_matter_s() {
        let title = |statements: &str| {
            let source = format!("---\ntitle: Matter\n---\nsequenceDiagram\n  {statements}A->>B: hi");
            rows(&render(&source, 40).unwrap(), GlyphSet::Unicode)[0].trim().to_owned()
        };

        assert_eq!(title(""), "Matter");
        assert_eq!(title("title One\n  Title: Two #amp; <b>\n  "), "Two & <b>");
        assert_eq!(title("title  \n  "), "┌───┐   ┌───┐");
    }

    #[test]
    fn a_diagram_draws_in_ascii_too() {
        let canvas = render("sequenceDiagram\n  A->>+B: hi\n  B-->>-A: yo\n  A-xB: no", 40).unwrap();

        insta::assert_snapshot!(rows(&canvas, GlyphSet::Ascii).join("\n"));
    }

    /// Mermaid draws a sequence diagram's text as SVG text, which shows tags and Markdown as written.
    #[test]
    fn emphasis_markup_is_drawn_as_written() {
        let canvas =
            render("sequenceDiagram\n  participant A as <b>Alice</b>\n  A->>B: <b>hi</b> **md**\n  Note over A: <i>n</i>", 60).unwrap();

        insta::assert_snapshot!(rows(&canvas, GlyphSet::Unicode).join("\n"));
    }

    /// Every corpus diagram mermaid accepts is drawn within the width.
    #[test]
    fn corpus_diagrams_are_drawn_within_80_columns() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("corpus/sequence");
        let mut too_wide = Vec::new();
        for entry in fs::read_dir(root).unwrap() {
            let path = entry.unwrap().path();
            match render(&fs::read_to_string(&path).unwrap(), 80) {
                Ok(canvas) => assert!(rows(&canvas, GlyphSet::Unicode).iter().all(|row| vt_canvas::text_width(row) <= 80), "{path:?}"),
                Err(Error::TooWide { .. }) => too_wide.push(path.file_name().unwrap().to_string_lossy().into_owned()),
                Err(_) => {}
            }
        }
        too_wide.sort();

        assert_eq!(too_wide, [""; 0]);
    }

    #[test]
    fn labels_wrap_at_spaces_before_heads_close_up() {
        let source = "sequenceDiagram\n  Alice->>Bob: a message far too long to stand on one line here";

        let wide = rows(&render(source, 100).unwrap(), GlyphSet::Unicode);
        let narrow = rows(&render(source, 30).unwrap(), GlyphSet::Unicode);

        assert_eq!(wide.len(), 10);
        assert!(narrow.len() > 10 && narrow.iter().all(|row| vt_canvas::text_width(row) <= 30), "{narrow:#?}");
        assert!(narrow.iter().any(|row| row.contains("Alice")), "{narrow:#?}");
    }

    #[test]
    fn heads_hug_their_names_before_a_word_is_broken() {
        let source = "sequenceDiagram\n  participant Checkout\n  participant Payments\n  participant Shipping";

        let padded = rows(&render(source, 40).unwrap(), GlyphSet::Unicode);
        let snug = rows(&render(source, 32).unwrap(), GlyphSet::Unicode);

        assert_eq!(padded[1], "│ Checkout │ │ Payments │ │ Shipping │");
        assert_eq!(snug[1], "│Checkout│ │Payments│ │Shipping│");
    }

    #[test]
    fn a_long_word_is_broken_or_cut_as_the_settings_say_once_nothing_else_fits() {
        let source = "sequenceDiagram\n  A->>B: Supercalifragilisticexpialidocious";

        let broken = rows(&render(source, 20).unwrap(), GlyphSet::Unicode);
        let cut = rows(&render_with(&source::prepare(source), Settings::new(20).long_words(LongWords::Cut)).unwrap(), GlyphSet::Unicode);

        assert!(broken.iter().any(|row| row.contains("Supercal")) && broken.iter().any(|row| row.contains("ocious")), "{broken:#?}");
        assert!(cut.iter().any(|row| row.contains('⋯')), "{cut:#?}");
    }

    #[test]
    fn a_diagram_that_cannot_fit_is_refused_with_its_narrowest_width() {
        let source = "sequenceDiagram\n  participant A\n  participant B\n  participant C\n  participant D";

        assert_eq!(render(source, 10).err(), Some(Error::TooWide { width: 15, max_width: 10 }));
    }

    #[test]
    fn the_label_of_a_message_to_itself_starts_every_line_by_the_loop() {
        let drawn = rows(&render("sequenceDiagram\n  A->>A: one two three<br>four", 40).unwrap(), GlyphSet::Unicode);

        let starts: Vec<usize> = ["one", "four"].iter().map(|word| drawn.iter().find_map(|row| row.find(word)).unwrap()).collect();
        assert_eq!(starts[0], starts[1], "{drawn:#?}");
    }

    #[test]
    fn a_lifeline_passes_behind_a_message_going_over_it() {
        let drawn =
            rows(&render("sequenceDiagram\n  participant A\n  participant B\n  participant C\n  A->>C: x", 40).unwrap(), GlyphSet::Unicode);

        let arrow = drawn.iter().find(|row| row.contains('►')).unwrap();
        assert!(!arrow.contains('┼') && arrow.trim().starts_with("│─"), "{arrow}");
    }

    const COLOURED: &str = "sequenceDiagram\n  box rgb(25, 113, 194) Our app\n    participant Enroll\n  end\n  participant Slack\n  Slack->>Enroll: click with trigger_id\n  rect rgba(47, 158, 68, 0.18)\n    Slack->>Enroll: view_submission\n  end";

    #[test]
    fn a_box_fills_its_area_and_a_faint_rect_only_takes_its_border() {
        insta::assert_snapshot!(painted(&render(COLOURED, 100).unwrap()));
    }

    #[test]
    fn a_rect_fills_the_area_behind_what_it_holds_but_notes_and_an_inner_rect_fills_its_own() {
        let source = "sequenceDiagram\n  rect rgb(200, 220, 255)\n    A->>+B: hi\n    Note over A: kept\n    rect rgb(30, 60, 120)\n      loop daily\n        B->>B: work\n      end\n    end\n    B-->>-A: done\n  end";

        insta::assert_snapshot!(painted(&render(source, 60).unwrap()));
    }

    #[test]
    fn a_faint_rect_keeps_the_fill_of_the_one_holding_it() {
        let source = "sequenceDiagram\n  rect rgb(204, 221, 255)\n    rect rgba(255, 0, 0, 0.3)\n      A->>B: hi\n    end\n  end";
        let canvas = render(source, 60).unwrap();

        let label = canvas.rows(GlyphSet::Unicode).flatten().find(|run| run.text.contains("hi")).unwrap();
        assert_eq!(label.role.fill.map(|fill| fill.to_string()).as_deref(), Some("#ccddff"));
    }

    #[test]
    fn colours_ignored_leave_every_cell_without_one() {
        let canvas = render_with(&source::prepare(COLOURED), Settings::new(100).styles(Styles::Ignored)).unwrap();

        assert!(canvas.rows(GlyphSet::Unicode).flatten().all(|run| run.role.colour.is_none() && run.role.fill.is_none()));
    }
}
