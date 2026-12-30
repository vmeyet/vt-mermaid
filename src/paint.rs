use std::fmt;

use crate::Role;

/// What a cell is drawn for, and the colours the diagram's source asks for it: the caller maps the role to a colour
/// where the source asks none.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Paint {
    /// What the cell is drawn for.
    pub role: Role,
    /// The colour of the cell's character, as the source's styles set it.
    pub colour: Option<Rgb>,
    /// The colour behind the cell's character, as the source's styles set it.
    ///
    /// Where `colour` is none, the role's colour may not read on it: black or white, whichever contrasts more, does.
    pub fill: Option<Rgb>,
}

impl From<Role> for Paint {
    fn from(role: Role) -> Self {
        Self { role, colour: None, fill: None }
    }
}

impl vt_canvas::Role for Paint {
    fn texture(self) -> u8 {
        vt_canvas::Role::texture(self.role)
    }
}

/// A colour as its red, green and blue parts; shown as `#rrggbb`.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    /// The red part.
    pub red: u8,
    /// The green part.
    pub green: u8,
    /// The blue part.
    pub blue: u8,
}

impl Rgb {
    pub(crate) const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }
}

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

/// Each row of `canvas` beside the colour of each of its cells, then the colour behind it, a letter per colour, `.`
/// where there is none; then which colour each letter is.
#[cfg(test)]
pub(crate) fn painted(canvas: &vt_canvas::Canvas<Paint>) -> String {
    let mut colours: Vec<Rgb> = Vec::new();
    let mut letter = |colour: Option<Rgb>| {
        let Some(colour) = colour else { return '.' };
        let index = colours.iter().position(|known| *known == colour).unwrap_or_else(|| {
            colours.push(colour);
            colours.len() - 1
        });
        letter_at(index)
    };
    let mut rows: Vec<String> = Vec::new();
    for runs in canvas.rows(vt_canvas::GlyphSet::Unicode) {
        let cells: Vec<(char, Paint)> = runs.iter().flat_map(|run| run.text.chars().map(|char| (char, run.role))).collect();
        let text: String = cells.iter().map(|(char, _)| char).collect();
        let colour: String = cells.iter().map(|(_, paint)| letter(paint.colour)).collect();
        let fill: String = cells.iter().map(|(_, paint)| letter(paint.fill)).collect();
        rows.push(format!("{text} │ {colour} │ {fill}"));
    }
    rows.extend(colours.iter().enumerate().map(|(index, colour)| format!("{} {colour}", letter_at(index))));
    rows.join("\n")
}

/// The letter naming the colour, or the URL, at `index` among those met.
#[cfg(test)]
pub(crate) fn letter_at(index: usize) -> char {
    char::from(b'a' + u8::try_from(index).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_state_of_a_bar_fills_with_a_character_of_its_own_in_ascii() {
        let mut canvas = vt_canvas::Canvas::new(1, 4).unwrap();
        for (y, role) in (0..).zip([Role::Node, Role::Done, Role::Active, Role::Critical]) {
            canvas.fill_row(y, 0..8, Paint::from(role));
        }

        assert_eq!(canvas.lines(vt_canvas::GlyphSet::Ascii).collect::<Vec<_>>(), ["#", "x", "*", "@"]);
    }

    #[test]
    fn a_colour_is_shown_as_six_hex_digits() {
        assert_eq!(Rgb::new(47, 158, 4).to_string(), "#2f9e04");
    }
}
