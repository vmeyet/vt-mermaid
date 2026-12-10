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
    pub fill: Option<Rgb>,
}

impl From<Role> for Paint {
    fn from(role: Role) -> Self {
        Self { role, colour: None, fill: None }
    }
}

impl vt_canvas::Role for Paint {}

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

impl fmt::Display for Rgb {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:02x}{:02x}{:02x}", self.red, self.green, self.blue)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colour_is_shown_as_six_hex_digits() {
        assert_eq!(Rgb { red: 47, green: 158, blue: 4 }.to_string(), "#2f9e04");
    }
}
