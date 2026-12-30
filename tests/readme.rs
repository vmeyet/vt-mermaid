//! The drawings of the README are what `render` draws: each file of `tests/readme/` is one of them.

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use vt_mermaid::GlyphSet;

    const README: &str = include_str!("../README.md");
    const WIDTH: u16 = 80;

    /// The characters past ASCII measured one cell wide in the fonts GitHub and crates.io ask for: a wider one, such as
    /// `⬥`, `⬤` or an emoji, shifts the rest of its row.
    const ONE_CELL_WIDE: &str = "─│┌┐└┘├┤┬┴┼╌╎┊╭╮╯╰╱╲█▉▊▋▌▍▎▏▕▲▼►◄△◆◇○●◐◉×«»";

    struct Sample {
        file: String,
        source: String,
        drawing: String,
    }

    fn samples() -> Vec<Sample> {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/readme");
        fs::read_dir(folder).unwrap().map(|entry| sample(&entry.unwrap().path())).collect()
    }

    fn sample(path: &Path) -> Sample {
        let source = fs::read_to_string(path).unwrap();
        let canvas = vt_mermaid::render(&source, WIDTH).unwrap();
        let drawing = canvas.lines(GlyphSet::Unicode).map(|line| format!("{}\n", line.trim_end())).collect();
        Sample { file: path.file_name().unwrap().to_string_lossy().into_owned(), source, drawing }
    }

    fn block(text: &str) -> String {
        format!("```text\n{text}```\n")
    }

    #[test]
    fn the_readme_shows_every_sample_as_it_is_drawn() {
        for Sample { file, drawing, .. } in samples() {
            assert!(
                README.contains(&block(&drawing)),
                "README.md is out of date: put this drawing of tests/readme/{file} in it\n{drawing}"
            );
        }
    }

    #[test]
    fn the_readme_shows_the_source_of_its_first_drawing() {
        let first = samples().into_iter().find(|sample| sample.file == "deploy.mmd").unwrap();

        assert!(README.contains(&block(&first.source)), "README.md is out of date: put tests/readme/deploy.mmd in it\n{}", first.source);
    }

    #[test]
    fn every_drawing_of_the_readme_is_a_sample() {
        let samples = samples();
        let drawings = README.split("```text\n").skip(1).map(|rest| rest.split("```").next().unwrap()).filter(|text| !text.is_ascii());

        for drawing in drawings {
            assert!(samples.iter().any(|sample| sample.drawing == drawing), "no file of tests/readme/ draws this:\n{drawing}");
        }
    }

    #[test]
    fn the_samples_line_up_in_a_browser() {
        for Sample { file, drawing, .. } in samples() {
            let wide: Vec<char> = drawing.chars().filter(|&glyph| !glyph.is_ascii() && !ONE_CELL_WIDE.contains(glyph)).collect();
            assert!(wide.is_empty(), "tests/readme/{file} draws {wide:?}, not known to be one cell wide: choose a sample without them");
        }
    }
}
