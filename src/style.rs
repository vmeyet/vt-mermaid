//! The styles a source gives a part (`classDef`, `style`, `linkStyle`): CSS declarations read into the colours and the
//! line they draw.

use std::collections::HashMap;

use vt_canvas::LineKind;

use crate::Role;
use crate::error::{Error, MAX_CLASSES, MAX_DECLARATIONS, MAX_NODE_CLASSES, MAX_STYLED_IDS};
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

/// The alpha under which a line or text colour is left out: too faint to tell from no colour.
const FAINTEST: f32 = 0.1;

/// The alpha under which a fill is left out: a fill fills every cell of a node, so a faint one, which barely tints
/// mermaid's node, would draw a solid block.
const FAINTEST_FILL: f32 = 0.5;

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
    /// Reads the declarations of `written`, split at `;` and at commas outside parentheses, in the order given: a
    /// property set again takes its last value, and one the reader does not know sets nothing; refused past
    /// [`MAX_DECLARATIONS`].
    pub(crate) fn read(written: &str) -> Result<Self, Error> {
        declarations(written).enumerate().try_fold(Self::default(), |read, (index, (property, value))| {
            if index == MAX_DECLARATIONS {
                return Err(Error::TooManyDeclarations { declarations: index + 1 });
            }
            Ok(read.with(property, value))
        })
    }

    /// These with `property` set to `value`; a property the reader does not know, or a value it cannot read, sets
    /// nothing, as CSS drops an invalid declaration.
    fn with(self, property: &str, value: &str) -> Self {
        let is = |name: &str| property.eq_ignore_ascii_case(name);
        if is("stroke") {
            Self { stroke: Declared::read(value, FAINTEST).or(self.stroke), ..self }
        } else if is("color") {
            Self { colour: Declared::read(value, FAINTEST).or(self.colour), ..self }
        } else if is("fill") {
            Self { fill: Declared::read(value, FAINTEST_FILL).or(self.fill), ..self }
        } else if is("stroke-width") {
            Self { heavy: pixels(value).map(|width| width >= HEAVY_PIXELS).or(self.heavy), ..self }
        } else if is("stroke-dasharray") {
            Self { dashed: dashes(value).or(self.dashed), ..self }
        } else {
            self
        }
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

/// A colour as a declaration sets it: one drawn, or one that draws none, as `none` or one too faint, which clears what
/// an earlier declaration set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Declared {
    Colour(Rgb),
    Nothing,
}

impl Declared {
    /// None when `value` is no colour; a colour fainter than `faintest` draws nothing.
    fn read(value: &str, faintest: f32) -> Option<Self> {
        if value.eq_ignore_ascii_case("none") {
            return Some(Self::Nothing);
        }
        let (rgb, alpha) = css_colour(value)?;
        Some(if alpha >= faintest { Self::Colour(rgb) } else { Self::Nothing })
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

impl Classes {
    /// Defines the class `name`, or adds `declarations` over its earlier ones; refused past [`MAX_CLASSES`].
    pub(crate) fn define(&mut self, name: &str, declarations: Declarations) -> Result<(), Error> {
        if let Some(class) = self.0.get_mut(name) {
            *class = class.then(declarations);
            return Ok(());
        }
        if self.0.len() == MAX_CLASSES {
            return Err(Error::TooManyClasses { classes: MAX_CLASSES + 1 });
        }
        self.0.insert(name.to_owned(), declarations);
        Ok(())
    }

    /// The style of a part given the classes `given` in turn, as mermaid applies them: `classDef default` first, then
    /// each class, then the part's `own` declarations.
    pub(crate) fn style(&self, given: impl IntoIterator<Item = impl AsRef<str>>, own: Declarations) -> Style {
        self.over(self.declared("default"), given, own)
    }

    /// The style of a part mermaid gives no `classDef default`: each class `given` in turn, then its `own` declarations.
    pub(crate) fn style_without_default(&self, given: impl IntoIterator<Item = impl AsRef<str>>, own: Declarations) -> Style {
        self.over(Declarations::default(), given, own)
    }

    fn over(&self, first: Declarations, given: impl IntoIterator<Item = impl AsRef<str>>, own: Declarations) -> Style {
        given.into_iter().fold(first, |applied, name| applied.then(self.declared(name.as_ref()))).then(own).style()
    }

    /// What the class `name` sets, nothing when it is not defined.
    pub(crate) fn declared(&self, name: &str) -> Declarations {
        self.0.get(name).copied().unwrap_or_default()
    }

    /// Each class and what it sets, sorted by name, for comparing with mermaid's.
    #[cfg(test)]
    pub(crate) fn listed(&self) -> Vec<(&str, Declarations)> {
        let mut classes: Vec<(&str, Declarations)> = self.0.iter().map(|(name, declared)| (name.as_str(), *declared)).collect();
        classes.sort_by_key(|&(name, _)| name);
        classes
    }
}

/// The styles given to one part of a diagram.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Styling {
    /// Its classes, in the order they are given.
    pub(crate) classes: Vec<String>,
    /// What it sets itself, over its classes.
    pub(crate) own: Declarations,
}

impl Styling {
    /// Gives it `classes` after those it has; refused past [`MAX_NODE_CLASSES`].
    pub(crate) fn give(&mut self, classes: &[impl AsRef<str>]) -> Result<(), Error> {
        check_node_classes(self.classes.len() + classes.len())?;
        self.classes.extend(classes.iter().map(|class| class.as_ref().to_owned()));
        Ok(())
    }

    /// Sets `declarations` over what it sets already.
    pub(crate) fn set(&mut self, declarations: Declarations) {
        self.own = self.own.then(declarations);
    }
}

impl Style {
    /// An area of a sequence diagram, a `rect` or a `box`, filled with the CSS colour `value`, its border in the same colour.
    pub(crate) fn area(value: &str) -> Self {
        let Some((rgb, alpha)) = css_colour(value) else { return Self::default() };
        let shown_from = |faintest| (alpha >= faintest).then_some(rgb);
        Self { stroke: shown_from(FAINTEST), fill: shown_from(FAINTEST_FILL), ..Self::default() }
    }

    /// The line drawn where the part would draw `kind` without styles.
    pub(crate) fn line_or(self, kind: LineKind) -> LineKind {
        self.line.unwrap_or(kind)
    }

    /// Lines drawn for `role`, in the stroke colour.
    pub(crate) const fn lines(self, role: Role) -> Paint {
        Paint { role, colour: self.stroke, fill: None }
    }

    /// Lines drawn for `role` inside a node's border, in the stroke colour on the fill.
    pub(crate) const fn lines_on_fill(self, role: Role) -> Paint {
        Paint { role, colour: self.stroke, fill: self.fill }
    }

    /// Text, in its colour on the fill.
    pub(crate) const fn text(self) -> Paint {
        Paint { role: Role::Label, colour: self.colour, fill: self.fill }
    }

    /// A title drawn for `role` on a frame, in the text colour. A frame does not draw its fill, and a colour chosen to
    /// read on that fill may not read without it, so with one the title keeps the colour of its role.
    pub(crate) const fn title(self, role: Role) -> Paint {
        let colour = if self.fill.is_some() { None } else { self.colour };
        Paint { role, colour, fill: None }
    }

    /// The empty cells inside a node's border, in the fill; none without one.
    pub(crate) fn inside(self) -> Option<Paint> {
        self.fill.map(|fill| Paint { role: Role::Plain, colour: None, fill: Some(fill) })
    }
}

/// The ids a styling statement lists, split at commas; refused past [`MAX_STYLED_IDS`].
pub(crate) fn split_styled_ids(list: &str) -> Result<impl Iterator<Item = &str>, Error> {
    check_styled_ids(list.split(',').count())?;
    Ok(list.split(','))
}

/// Refuses a styling statement listing more than [`MAX_STYLED_IDS`] ids.
pub(crate) const fn check_styled_ids(ids: usize) -> Result<(), Error> {
    if ids > MAX_STYLED_IDS { Err(Error::TooManyStyledIds { ids }) } else { Ok(()) }
}

/// Refuses a node given more than [`MAX_NODE_CLASSES`] classes.
pub(crate) const fn check_node_classes(classes: usize) -> Result<(), Error> {
    if classes > MAX_NODE_CLASSES { Err(Error::TooManyNodeClasses { classes }) } else { Ok(()) }
}

/// Each `property: value` of `text`, split at `;` and at commas outside parentheses, `!important` left out whatever
/// its case and spacing.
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
        Some((property.trim(), without_important(value.trim())))
    })
}

fn without_important(value: &str) -> &str {
    match value.rsplit_once('!') {
        Some((before, after)) if after.trim().eq_ignore_ascii_case("important") => before.trim_end(),
        _ => value,
    }
}

/// A CSS colour and its alpha, from 0 to 1: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb(…)`, `rgba(…)`, `hsl(…)`,
/// `hsla(…)`, a name or `transparent`.
fn css_colour(value: &str) -> Option<(Rgb, f32)> {
    match value.strip_prefix('#') {
        Some(hex) => hex_colour(hex),
        None if value.ends_with(')') => function_colour(value),
        None if value.eq_ignore_ascii_case("transparent") => Some((Rgb::new(0, 0, 0), 0.0)),
        None => named_colour(value).map(|rgb| (rgb, 1.0)),
    }
}

/// A short form, a digit per part, reads each digit twice.
fn hex_colour(hex: &str) -> Option<(Rgb, f32)> {
    let (width, scale) = match hex.len() {
        3 | 4 => (1, 17),
        6 | 8 => (2, 1),
        _ => return None,
    };
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let part = |index: usize| {
        hex.get(index * width..(index + 1) * width).and_then(|digits| u8::from_str_radix(digits, 16).ok()).map(|value| value * scale)
    };
    let alpha = part(3).map_or(1.0, |alpha| f32::from(alpha) / 255.0);
    Some((Rgb::new(part(0)?, part(1)?, part(2)?), alpha))
}

/// `rgb(…)`, `rgba(…)`, `hsl(…)` or `hsla(…)`, the name right before its arguments: red, green and blue as numbers or
/// percentages; hue in degrees, saturation and lightness as percentages.
fn function_colour(value: &str) -> Option<(Rgb, f32)> {
    let (name, inside) = value.strip_suffix(')')?.split_once('(')?;
    let ([first, second, third], alpha) = arguments(inside)?;
    let alpha = alpha.map_or(Some(1.0), |alpha| number(alpha, 1.0))?;
    let is = |wanted: &str| name.eq_ignore_ascii_case(wanted);
    let channel = |part| number(part, 255.0).map(|value| byte(value / 255.0));
    let rgb = if is("rgb") || is("rgba") {
        Rgb::new(channel(first)?, channel(second)?, channel(third)?)
    } else if is("hsl") || is("hsla") {
        let hue = decimal(first.strip_suffix("deg").unwrap_or(first)).filter(|hue| hue.is_finite())?;
        hsl(hue, percentage(second)?, percentage(third)?)
    } else {
        return None;
    };
    Some((rgb, alpha))
}

/// A colour function's three parts and its alpha, written `a, b, c[, alpha]` or `a b c[ / alpha]`, none left empty.
fn arguments(inside: &str) -> Option<([&str; 3], Option<&str>)> {
    let commas = inside.contains(',');
    let (parts, after_slash) = match inside.split_once('/') {
        Some((parts, alpha)) if !commas => (parts, Some(alpha.trim())),
        _ => (inside, None),
    };
    let apart = |char: char| if commas { char == ',' } else { char.is_whitespace() };
    let mut parts = parts.split(apart).map(str::trim).filter(|part| commas || !part.is_empty());
    let three = [parts.next()?, parts.next()?, parts.next()?];
    let alpha = if commas { parts.next() } else { after_slash };
    let filled = three.iter().chain(alpha.iter()).all(|part| !part.is_empty() && !part.contains(char::is_whitespace));
    (filled && parts.next().is_none()).then_some((three, alpha))
}

/// The colour of `hue` degrees at `saturation` and `lightness`, each from 0 to 1, as CSS converts it.
fn hsl(hue: f32, saturation: f32, lightness: f32) -> Rgb {
    let hue = hue.rem_euclid(360.0) / 30.0;
    let reach = saturation * lightness.min(1.0 - lightness);
    let part = |offset: f32| {
        let turn = (offset + hue) % 12.0;
        lightness - reach * (turn - 3.0).min(9.0 - turn).clamp(-1.0, 1.0)
    };
    Rgb::new(byte(part(0.0)), byte(part(8.0)), byte(part(4.0)))
}

/// `share`, from 0 to 1, of 255.
fn byte(share: f32) -> u8 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "clamped within 0 to 255")]
    let byte = (share.clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

/// A number from 0 to `whole`, which a percentage is a part of; past either end, that end.
fn number(text: &str, whole: f32) -> Option<f32> {
    let (digits, scale) = match text.strip_suffix('%') {
        Some(percent) => (percent, whole / 100.0),
        None => (text, 1.0),
    };
    Some((decimal(digits)? * scale).clamp(0.0, whole))
}

/// A percentage from 0 to 1, its `%` left out or not, as CSS reads a saturation or a lightness.
fn percentage(text: &str) -> Option<f32> {
    number(text.strip_suffix('%').unwrap_or(text), 100.0).map(|percent| percent / 100.0)
}

/// A decimal number, written with digits, a point, a sign and an exponent only; infinite past `f32`'s range.
fn decimal(text: &str) -> Option<f32> {
    let text = text.trim();
    let plain = !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E'));
    if !plain {
        return None;
    }
    text.parse().ok()
}

/// A CSS colour name, whatever its case.
pub(crate) fn named_colour(name: &str) -> Option<Rgb> {
    let at = NAMED_COLOURS.binary_search_by(|(known, _)| known.bytes().cmp(name.bytes().map(|byte| byte.to_ascii_lowercase()))).ok()?;
    let [_, red, green, blue] = NAMED_COLOURS[at].1.to_be_bytes();
    Some(Rgb::new(red, green, blue))
}

/// CSS's named colours, sorted by name.
#[rustfmt::skip]
const NAMED_COLOURS: [(&str, u32); 148] = [
    ("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff), ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff), ("beige", 0xf5f5dc), ("bisque", 0xffe4c4), ("black", 0x000000), ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a), ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00), ("chocolate", 0xd2691e), ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed), ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c), ("cyan", 0x00ffff),
    ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b), ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400), ("darkgrey", 0xa9a9a9), ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f), ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc), ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f), ("darkslateblue", 0x483d8b), ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f), ("darkturquoise", 0x00ced1), ("darkviolet", 0x9400d3), ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff), ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22), ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc), ("ghostwhite", 0xf8f8ff), ("gold", 0xffd700), ("goldenrod", 0xdaa520),
    ("gray", 0x808080), ("green", 0x008000), ("greenyellow", 0xadff2f), ("grey", 0x808080), ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c), ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa), ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00), ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080), ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3), ("lightgreen", 0x90ee90), ("lightgrey", 0xd3d3d3), ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa), ("lightskyblue", 0x87cefa), ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899), ("lightsteelblue", 0xb0c4de), ("lightyellow", 0xffffe0), ("lime", 0x00ff00),
    ("limegreen", 0x32cd32), ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa), ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3), ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee), ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585), ("midnightblue", 0x191970), ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1), ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080),
    ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23), ("orange", 0xffa500),
    ("orangered", 0xff4500), ("orchid", 0xda70d6), ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee), ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f), ("pink", 0xffc0cb), ("plum", 0xdda0dd), ("powderblue", 0xb0e0e6), ("purple", 0x800080),
    ("rebeccapurple", 0x663399), ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460), ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee), ("sienna", 0xa0522d), ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd), ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f), ("steelblue", 0x4682b4), ("tan", 0xd2b48c), ("teal", 0x008080), ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347), ("turquoise", 0x40e0d0), ("violet", 0xee82ee), ("wheat", 0xf5deb3), ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5), ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
];

/// Whether a `stroke-dasharray` dashes the line: some length of it is over 0; `none` or none written does not.
fn dashes(value: &str) -> Option<bool> {
    if value.eq_ignore_ascii_case("none") {
        return Some(false);
    }
    value.split([',', ' ']).filter(|part| !part.is_empty()).try_fold(false, |dashed, part| {
        let length = pixels(part).filter(|length| *length >= 0.0)?;
        Some(dashed || length > 0.0)
    })
}

/// The pixels of a `stroke-width`: a number, `px` or none after it.
fn pixels(value: &str) -> Option<f32> {
    decimal(value.strip_suffix("px").unwrap_or(value)).filter(|pixels| pixels.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declarations(written: &str) -> Declarations {
        Declarations::read(written).unwrap()
    }

    fn read(written: &str) -> Style {
        declarations(written).style()
    }

    fn colour_of(value: &str) -> Option<Rgb> {
        read(&format!("stroke:{value}")).stroke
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
            "reddish",
            "none",
            "transparent",
            "#12",
            "#12345",
            "#ggg",
            "#ée",
            "rgb(1, 2)",
            "rgb(1, 2, 3, 4, 5)",
            "rgb(1, 2, nan)",
            "rgb(1, 2, inf)",
            "rgb(1, 2, 3",
            "rgb (1, 2, 3)",
            "rgb(1,,2,3)",
            "rgb(1 2 3 4)",
            "rgb(1, 2 3)",
            "hsl(1, 2%)",
            "lab(1, 2, 3)",
        ] {
            assert_eq!(colour_of(value), None, "{value}");
        }
    }

    #[test]
    fn a_channel_past_the_range_of_a_number_is_brought_down_to_255() {
        assert_eq!(colour_of("rgb(1e39, 0, 0)"), Some(Rgb::new(255, 0, 0)));
    }

    #[test]
    fn named_colours_are_read_whatever_their_case() {
        assert_eq!(colour_of("red"), Some(Rgb::new(255, 0, 0)));
        assert_eq!(colour_of("Purple"), Some(Rgb::new(0x80, 0, 0x80)));
        assert_eq!(colour_of("WHITE"), Some(Rgb::new(255, 255, 255)));
        assert_eq!(colour_of("rebeccapurple"), Some(Rgb::new(0x66, 0x33, 0x99)));
    }

    #[test]
    fn named_colours_are_sorted_lowercase_for_the_search() {
        assert!(NAMED_COLOURS.windows(2).all(|pair| pair[0].0 < pair[1].0));
        assert!(NAMED_COLOURS.iter().all(|(name, _)| name.bytes().all(|byte| byte.is_ascii_lowercase())));
    }

    #[test]
    fn hsl_colours_are_read_with_commas_spaces_degrees_or_bare_percentages() {
        assert_eq!(colour_of("hsl(0, 100%, 50%)"), Some(Rgb::new(255, 0, 0)));
        assert_eq!(colour_of("HSLA(120deg 100% 25% / 0.5)"), Some(Rgb::new(0, 128, 0)));
        assert_eq!(colour_of("hsl(-120, 100, 50)"), Some(Rgb::new(0, 0, 255)));
        assert_eq!(colour_of("hsl(0, 0%, 100%)"), Some(Rgb::new(255, 255, 255)));
    }

    #[test]
    fn a_fill_fainter_than_a_half_is_left_out_while_a_line_keeps_its_colour_down_to_a_tenth() {
        assert_eq!(read("fill:#ff000020").fill, None);
        assert_eq!(read("fill:rgba(255, 0, 0, 0.5)").fill, Some(Rgb::new(255, 0, 0)));
        assert_eq!(read("stroke:rgba(255, 0, 0, 0.18)").stroke, Some(Rgb::new(255, 0, 0)));
        assert_eq!(read("fill:#00f;fill:#ff000020").fill, None);
    }

    #[test]
    fn a_value_that_cannot_be_read_leaves_the_earlier_one() {
        assert_eq!(read("stroke:#f00;stroke:reddish").stroke, Some(Rgb::new(255, 0, 0)));
        for width in ["thick", "1em", "4pt"] {
            assert_eq!(read(&format!("stroke-width:4px;stroke-width:{width}")).line, Some(LineKind::Heavy), "{width}");
        }
        assert_eq!(read("stroke-dasharray:5;stroke-dasharray:dotted").line, Some(LineKind::Dashed));
    }

    #[test]
    fn a_dasharray_without_a_length_over_zero_is_not_dashed() {
        for value in ["", "0 0", "0px", "none", "0, 0"] {
            assert_eq!(read(&format!("stroke-dasharray:{value}")).line, Some(LineKind::Light), "{value:?}");
        }
        assert_eq!(read("stroke-dasharray:0 4px").line, Some(LineKind::Dashed));
    }

    #[test]
    fn important_is_left_out_whatever_its_case_and_spacing() {
        assert_eq!(read("stroke:#f00 ! IMPORTANT").stroke, Some(Rgb::new(255, 0, 0)));
        assert_eq!(read("stroke:#0f0!Important ").stroke, Some(Rgb::new(0, 255, 0)));
    }

    #[test]
    fn each_property_takes_its_last_value() {
        let style = read("fill:#ffc9c9,stroke:#e03131,color:#1a1a1a ,stroke:#2f9e44 !important");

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
        assert_eq!(read("fill:rgb(1,2,3),stroke:#000").fill, Some(Rgb::new(1, 2, 3)));
        assert_eq!(read("fill:#fff;stroke:#000").stroke, Some(Rgb::new(0, 0, 0)));
    }

    #[test]
    fn a_wide_stroke_is_heavy_a_narrow_one_light_and_a_dashed_one_dashed_whatever_its_width() {
        assert_eq!(read("stroke-width:4px").line, Some(LineKind::Heavy));
        assert_eq!(read("stroke-width: 3").line, Some(LineKind::Heavy));
        assert_eq!(read("stroke-width:2.5px").line, Some(LineKind::Light));
        assert_eq!(read("stroke-width:4px,stroke-dasharray: 6 4").line, Some(LineKind::Dashed));
        assert_eq!(read("stroke-dasharray:none").line, Some(LineKind::Light));
        assert_eq!(read("stroke:#000").line, None);
    }

    #[test]
    fn a_property_set_to_what_cannot_be_drawn_clears_what_an_earlier_one_set() {
        let class = declarations("stroke:#f00,fill:#fff");

        assert_eq!(class.then(declarations("stroke:none")).style(), Style { fill: Some(Rgb::new(255, 255, 255)), ..Style::default() });
    }

    #[test]
    fn a_class_is_read_once_and_given_in_turn_after_the_default_one() {
        let mut classes = Classes::default();
        for (name, written) in [("hot", "stroke:#f00"), ("default", "fill:#fff"), ("cold", "stroke:#00f"), ("hot", "color:#000")] {
            classes.define(name, declarations(written)).unwrap();
        }

        let style = classes.style(["hot", "cold", "hot", "unknown"], declarations("color:#0f0"));

        let expected =
            Style { stroke: Some(Rgb::new(255, 0, 0)), colour: Some(Rgb::new(0, 255, 0)), fill: Some(Rgb::new(255, 255, 255)), line: None };
        assert_eq!(style, expected);
    }

    #[test]
    fn a_part_without_the_default_class_takes_only_its_own() {
        let mut classes = Classes::default();
        classes.define("default", declarations("fill:#fff")).unwrap();
        classes.define("hot", declarations("stroke:#f00")).unwrap();

        assert_eq!(classes.style_without_default(["hot"], Declarations::default()), read("stroke:#f00"));
    }

    #[test]
    fn a_frame_s_title_takes_its_colour_only_without_a_fill() {
        let title = |written: &str| read(written).title(Role::Group);

        assert_eq!(title("color:#fff").colour, Some(Rgb::new(255, 255, 255)));
        assert_eq!(title("fill:#900,color:#fff"), Role::Group.into());
    }

    #[test]
    fn a_line_left_unstyled_keeps_its_kind() {
        assert_eq!(Style::default().line_or(LineKind::Heavy), LineKind::Heavy);
        assert_eq!(read("stroke-dasharray:5").line_or(LineKind::Heavy), LineKind::Dashed);
    }

    #[test]
    fn a_style_at_the_declaration_limit_is_read_and_one_over_it_refused() {
        let style = |count: usize| vec!["fill:#fff"; count].join(";");

        assert_eq!(Declarations::read(&style(MAX_DECLARATIONS)).map(Declarations::style), Ok(read("fill:#fff")));
        assert_eq!(
            Declarations::read(&style(MAX_DECLARATIONS + 1)),
            Err(Error::TooManyDeclarations { declarations: MAX_DECLARATIONS + 1 })
        );
    }

    fn classes_at_the_limit() -> Classes {
        let mut classes = Classes::default();
        for index in 0..MAX_CLASSES {
            classes.define(&format!("c{index}"), Declarations::default()).unwrap();
        }
        classes
    }

    #[test]
    fn classes_up_to_the_limit_are_defined_and_one_more_refused() {
        assert_eq!(
            classes_at_the_limit().define("one more", Declarations::default()),
            Err(Error::TooManyClasses { classes: MAX_CLASSES + 1 })
        );
    }

    #[test]
    fn a_class_defined_again_is_not_counted_twice() {
        assert_eq!(classes_at_the_limit().define("c0", declarations("fill:#fff")), Ok(()));
    }

    #[test]
    fn a_statement_listing_ids_up_to_the_limit_is_read_and_one_over_it_refused() {
        let list = |count: usize| vec!["A"; count].join(",");

        assert_eq!(split_styled_ids(&list(MAX_STYLED_IDS)).map(Iterator::count), Ok(MAX_STYLED_IDS));
        assert_eq!(
            split_styled_ids(&list(MAX_STYLED_IDS + 1)).map(Iterator::count),
            Err(Error::TooManyStyledIds { ids: MAX_STYLED_IDS + 1 })
        );
    }

    #[test]
    fn a_node_given_classes_up_to_the_limit_is_kept_and_one_more_refused() {
        assert_eq!(check_node_classes(MAX_NODE_CLASSES), Ok(()));
        assert_eq!(check_node_classes(MAX_NODE_CLASSES + 1), Err(Error::TooManyNodeClasses { classes: MAX_NODE_CLASSES + 1 }));
    }
}
