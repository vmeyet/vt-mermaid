//! The styles a source gives a part (`classDef`, `style`, `linkStyle`): CSS declarations read into the colours and the
//! line they draw.

use std::collections::HashMap;

use vt_canvas::LineKind;

use crate::Role;
use crate::paint::{Paint, Rgb};

/// What a part's styles ask for, each `None` where they ask nothing, so the part draws as it would without them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Style {
    /// `stroke`: a node's border, an edge's line and tips.
    pub(crate) stroke: Option<Rgb>,
    /// `color`: the text.
    pub(crate) colour: Option<Rgb>,
    /// `fill`: behind a node's text, inside its border.
    pub(crate) fill: Option<Rgb>,
    /// `stroke-dasharray` is dashed, else a `stroke-width` of [`HEAVY_PIXELS`] or more heavy, else light.
    pub(crate) line: Option<LineKind>,
}

/// Pixels of `stroke-width` from which a line draws heavy: mermaid's lines are 1 or 2 pixels wide unless styled.
const HEAVY_PIXELS: f32 = 3.0;

/// The alpha under which a colour is left out: too faint to tell from no colour.
const FAINTEST: f32 = 0.1;

/// What a part's declarations set, each property its last value, `None` where none sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Declarations {
    stroke: Option<Declared>,
    colour: Option<Declared>,
    fill: Option<Declared>,
    /// `stroke-width`: whether it is [`HEAVY_PIXELS`] or more.
    heavy: Option<bool>,
    /// `stroke-dasharray`: whether it dashes the line.
    dashed: Option<bool>,
}

impl Declarations {
    /// Reads the declarations of `written`, mermaid's styles as the parser splits them at commas, in the order given: a
    /// property set again takes its last value, and one the reader does not know sets nothing.
    pub(crate) fn read(written: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        let joined = written.into_iter().fold(String::new(), |mut joined, part| {
            if !joined.is_empty() {
                joined.push(',');
            }
            joined.push_str(part.as_ref());
            joined
        });
        declarations(&joined).fold(Self::default(), |read, (property, value)| match property.to_ascii_lowercase().as_str() {
            "stroke" => Self { stroke: Some(Declared::read(value)), ..read },
            "color" => Self { colour: Some(Declared::read(value)), ..read },
            "fill" => Self { fill: Some(Declared::read(value)), ..read },
            "stroke-width" => Self { heavy: pixels(value).map(|width| width >= HEAVY_PIXELS), ..read },
            "stroke-dasharray" => Self { dashed: Some(!matches!(value, "none" | "0")), ..read },
            _ => read,
        })
    }

    /// These, then `later` over them: each property `later` sets takes its value.
    pub(crate) fn then(self, later: Self) -> Self {
        Self {
            stroke: later.stroke.or(self.stroke),
            colour: later.colour.or(self.colour),
            fill: later.fill.or(self.fill),
            heavy: later.heavy.or(self.heavy),
            dashed: later.dashed.or(self.dashed),
        }
    }

    /// The style they ask for: dashed when `stroke-dasharray` says so, else heavy or light as `stroke-width` says, else
    /// light once either is set.
    pub(crate) fn style(self) -> Style {
        let line = match (self.dashed, self.heavy) {
            (Some(true), _) => Some(LineKind::Dashed),
            (_, Some(true)) => Some(LineKind::Heavy),
            (Some(false), _) | (_, Some(false)) => Some(LineKind::Light),
            (None, None) => None,
        };
        let drawn = |declared: Option<Declared>| declared.and_then(Declared::colour);
        Style { stroke: drawn(self.stroke), colour: drawn(self.colour), fill: drawn(self.fill), line }
    }
}

/// A colour as a declaration sets it: one drawn, or one that draws none, as `none`, which clears what an earlier
/// declaration set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declared {
    Colour(Rgb),
    Nothing,
}

impl Declared {
    fn read(value: &str) -> Self {
        colour(value).map_or(Self::Nothing, Self::Colour)
    }

    const fn colour(self) -> Option<Rgb> {
        match self {
            Self::Colour(colour) => Some(colour),
            Self::Nothing => None,
        }
    }
}

/// The classes a diagram defines (`classDef`), each read once, however many parts it is given to.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Classes(HashMap<String, Declarations>);

impl<'a> FromIterator<(&'a str, Declarations)> for Classes {
    /// A class defined twice keeps both, the later over the earlier.
    fn from_iter<T: IntoIterator<Item = (&'a str, Declarations)>>(defined: T) -> Self {
        let mut classes: HashMap<String, Declarations> = HashMap::new();
        for (name, declarations) in defined {
            let class = classes.entry(name.to_owned()).or_default();
            *class = class.then(declarations);
        }
        Self(classes)
    }
}

impl Classes {
    /// The style of a part given the classes `given` in turn, as mermaid applies them: `classDef default` first, then
    /// each class, then the part's `own` declarations.
    pub(crate) fn style<'a>(&self, given: impl IntoIterator<Item = &'a str>, own: Declarations) -> Style {
        let class = |name: &str| self.0.get(name).copied().unwrap_or_default();
        let applied = std::iter::once("default").chain(given).map(class).fold(Declarations::default(), Declarations::then);
        applied.then(own).style()
    }
}

impl Style {
    /// Reads `written` as [`Declarations::read`] does, into the style it asks for.
    pub(crate) fn read(written: impl IntoIterator<Item = impl AsRef<str>>) -> Self {
        Declarations::read(written).style()
    }

    /// Lines and text in `colour`, without a fill, as a sequence diagram's `rect` and `box` draw what they hold.
    pub(crate) const fn coloured(colour: Option<Rgb>) -> Self {
        Self { stroke: colour, colour, fill: None, line: None }
    }

    /// The line drawn where the part would draw `kind` without styles.
    pub(crate) fn line_or(self, kind: LineKind) -> LineKind {
        self.line.unwrap_or(kind)
    }

    /// Lines drawn for `role`, in the stroke colour.
    pub(crate) const fn lines(self, role: Role) -> Paint {
        Paint { role, colour: self.stroke, fill: None }
    }

    /// Text, in its colour on the fill.
    pub(crate) const fn text(self) -> Paint {
        Paint { role: Role::Label, colour: self.colour, fill: self.fill }
    }

    /// The empty cells inside a node's border, in the fill; none without one.
    pub(crate) fn inside(self) -> Option<Paint> {
        self.fill.map(|fill| Paint { role: Role::Plain, colour: None, fill: Some(fill) })
    }
}

/// Each `property: value` of `text`, split at `;` and at commas outside parentheses, `!important` left out.
fn declarations(text: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut depth = 0_usize;
    let split = text.split(move |char| {
        match char {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        char == ';' || (char == ',' && depth == 0)
    });
    split.filter_map(|declaration| {
        let (property, value) = declaration.split_once(':')?;
        let value = value.trim();
        Some((property.trim(), value.strip_suffix("!important").unwrap_or(value).trim_end()))
    })
}

/// A CSS colour written `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(…)` or `rgba(…)`; none once fainter than [`FAINTEST`].
///
/// A terminal has no backdrop to blend a faint colour into, so the alpha only says whether the colour shows.
pub(crate) fn colour(value: &str) -> Option<Rgb> {
    let (rgb, alpha) = match value.strip_prefix('#') {
        Some(hex) => hex_colour(hex)?,
        None => function_colour(value)?,
    };
    (alpha >= FAINTEST).then_some(rgb)
}

/// A short form, a digit per part, reads each digit twice.
fn hex_colour(hex: &str) -> Option<(Rgb, f32)> {
    let digits: Vec<u8> = hex.chars().map(|digit| digit.to_digit(16).and_then(|value| u8::try_from(value).ok())).collect::<Option<_>>()?;
    let pairs: Vec<u8> = match digits.len() {
        3 | 4 => digits.iter().map(|digit| digit * 17).collect(),
        6 | 8 => digits.chunks(2).map(|pair| pair[0] * 16 + pair[1]).collect(),
        _ => return None,
    };
    let alpha = pairs.get(3).map_or(1.0, |alpha| f32::from(*alpha) / 255.0);
    Some((Rgb::new(pairs[0], pairs[1], pairs[2]), alpha))
}

/// `rgb(r, g, b)`, `rgba(r, g, b, a)` or the same parted by spaces and a `/` before the alpha; parts are numbers or
/// percentages.
fn function_colour(value: &str) -> Option<(Rgb, f32)> {
    let lower = value.to_ascii_lowercase();
    let inside = lower.strip_prefix("rgba").or_else(|| lower.strip_prefix("rgb"))?.trim_start().strip_prefix('(')?.strip_suffix(')')?;
    let parts: Vec<&str> = inside.split([',', '/', ' ']).filter(|part| !part.is_empty()).collect();
    let (red, green, blue, alpha) = match parts.as_slice() {
        [red, green, blue] => (red, green, blue, 1.0),
        [red, green, blue, alpha] => (red, green, blue, number(alpha, 1.0)?),
        _ => return None,
    };
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "`number` keeps the value within 0 to 255")]
    let channel = |part: &str| number(part, 255.0).map(|value| value.round() as u8);
    Some((Rgb::new(channel(red)?, channel(green)?, channel(blue)?), alpha))
}

/// A number from 0 to `whole`, which a percentage is a part of; past either end, that end.
fn number(text: &str, whole: f32) -> Option<f32> {
    let (digits, scale) = match text.strip_suffix('%') {
        Some(percent) => (percent, whole / 100.0),
        None => (text, 1.0),
    };
    let value = digits.trim().parse::<f32>().ok().filter(|value| value.is_finite())?;
    Some((value * scale).clamp(0.0, whole))
}

/// The pixels of a `stroke-width`: a number, `px` or none after it.
fn pixels(value: &str) -> Option<f32> {
    value.strip_suffix("px").unwrap_or(value).trim().parse::<f32>().ok().filter(|value| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(written: &[&str]) -> Style {
        Style::read(written)
    }

    fn colour_of(value: &str) -> Option<Rgb> {
        read(&[&format!("stroke:{value}")]).stroke
    }

    #[test]
    fn hex_colours_are_read_in_three_four_six_and_eight_digits() {
        assert_eq!(colour_of("#2f9e44"), Some(Rgb::new(0x2f, 0x9e, 0x44)));
        assert_eq!(colour_of("#F0a"), Some(Rgb::new(0xff, 0x00, 0xaa)));
        assert_eq!(colour_of("#f0a8"), Some(Rgb::new(0xff, 0x00, 0xaa)));
        assert_eq!(colour_of("#2f9e4480"), Some(Rgb::new(0x2f, 0x9e, 0x44)));
    }

    #[test]
    fn colour_functions_are_read_with_commas_spaces_or_percentages() {
        assert_eq!(colour_of("rgb(47, 158, 68)"), Some(Rgb::new(47, 158, 68)));
        assert_eq!(colour_of("RGBA(47,158,68,0.18)"), Some(Rgb::new(47, 158, 68)));
        assert_eq!(colour_of("rgb(100% 0% 50% / 50%)"), Some(Rgb::new(255, 0, 128)));
        assert_eq!(colour_of("rgb(300, -4, 1e3)"), Some(Rgb::new(255, 0, 255)));
    }

    #[test]
    fn a_colour_fainter_than_a_tenth_is_none() {
        assert_eq!(colour_of("rgba(47, 158, 68, 0.09)"), None);
        assert_eq!(colour_of("rgba(47, 158, 68, 0.1)"), Some(Rgb::new(47, 158, 68)));
        assert_eq!(colour_of("#2f9e4400"), None);
    }

    #[test]
    fn a_value_that_is_no_colour_read_here_is_none() {
        for value in [
            "red",
            "none",
            "#12",
            "#12345",
            "#ggg",
            "#ée",
            "rgb(1, 2)",
            "rgb(1, 2, 3, 4, 5)",
            "rgb(1, 2, nan)",
            "rgb(1, 2, 3",
            "hsl(1, 2%, 3%)",
        ] {
            assert_eq!(colour_of(value), None, "{value}");
        }
    }

    #[test]
    fn each_property_takes_its_last_value() {
        let style = read(&["fill:#ffc9c9", "stroke:#e03131", "color:#1a1a1a ", "stroke:#2f9e44 !important"]);

        assert_eq!(
            style,
            Style {
                stroke: Some(Rgb::new(0x2f, 0x9e, 0x44)),
                colour: Some(Rgb::new(0x1a, 0x1a, 0x1a)),
                fill: Some(Rgb::new(0xff, 0xc9, 0xc9)),
                line: None
            }
        );
    }

    #[test]
    fn a_colour_function_split_at_its_commas_is_read_whole() {
        assert_eq!(read(&["fill:rgb(1", "2", "3)", "stroke:#000"]).fill, Some(Rgb::new(1, 2, 3)));
        assert_eq!(read(&["fill:#fff;stroke:#000"]).stroke, Some(Rgb::new(0, 0, 0)));
    }

    #[test]
    fn a_wide_stroke_is_heavy_a_narrow_one_light_and_a_dashed_one_dashed_whatever_its_width() {
        assert_eq!(read(&["stroke-width:4px"]).line, Some(LineKind::Heavy));
        assert_eq!(read(&["stroke-width: 3"]).line, Some(LineKind::Heavy));
        assert_eq!(read(&["stroke-width:2.5px"]).line, Some(LineKind::Light));
        assert_eq!(read(&["stroke-width:4px", "stroke-dasharray: 6 4"]).line, Some(LineKind::Dashed));
        assert_eq!(read(&["stroke-dasharray:none"]).line, Some(LineKind::Light));
        assert_eq!(read(&["stroke:#000"]).line, None);
    }

    #[test]
    fn a_property_set_to_what_cannot_be_drawn_clears_what_an_earlier_one_set() {
        let class = Declarations::read(["stroke:#f00", "fill:#fff"]);

        assert_eq!(
            class.then(Declarations::read(["stroke:none"])).style(),
            Style { fill: Some(Rgb::new(255, 255, 255)), ..Style::default() }
        );
    }

    #[test]
    fn a_class_is_read_once_and_given_in_turn_after_the_default_one() {
        let classes: Classes = [("hot", "stroke:#f00"), ("default", "fill:#fff"), ("cold", "stroke:#00f"), ("hot", "color:#000")]
            .into_iter()
            .map(|(name, written)| (name, Declarations::read([written])))
            .collect();

        let style = classes.style(["hot", "cold", "hot", "unknown"], Declarations::read(["color:#0f0"]));

        let expected =
            Style { stroke: Some(Rgb::new(255, 0, 0)), colour: Some(Rgb::new(0, 255, 0)), fill: Some(Rgb::new(255, 255, 255)), line: None };
        assert_eq!(style, expected);
    }

    #[test]
    fn a_line_left_unstyled_keeps_its_kind() {
        assert_eq!(Style::default().line_or(LineKind::Heavy), LineKind::Heavy);
        assert_eq!(read(&["stroke-dasharray:5"]).line_or(LineKind::Heavy), LineKind::Dashed);
    }
}
