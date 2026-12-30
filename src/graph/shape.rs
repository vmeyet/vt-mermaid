use vt_canvas::{Canvas, Direction, LineKind, Point, Rect, Shape, Tip};

use super::diagram::{Figure, Ways};
use super::port;
use crate::cell::cell;
use crate::label::Label;
use crate::style::Style;
use crate::{Paint, Role};

/// Columns and rows a block covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Size {
    pub(crate) width: u16,
    pub(crate) height: u16,
}

/// Columns and rows of a node, its outline included, so its text has a space on each side; each compartment adds
/// its rule and its lines; a bar lies across `flow`.
pub(crate) fn size(figure: Figure, label: &Label, compartments: &[Label], flow: Direction) -> Size {
    match figure {
        Figure::Shape(shape) => outlined(shape, label, compartments),
        Figure::Pointing(_) => {
            let size = outlined(Shape::Rectangle, label, compartments);
            Size { width: size.width.max(POINTING_WIDTH), ..size }
        }
        Figure::Symbol(_) | Figure::Junction => Size { width: 1, height: 1 },
        Figure::Bar { length } if matches!(flow, Direction::Down | Direction::Up) => Size { width: length, height: 1 },
        Figure::Bar { length } => Size { width: 1, height: length },
    }
}

/// Columns of the narrowest pointing box, as wide as a box around one character, so a head on its top or bottom
/// stands off the corners.
const POINTING_WIDTH: u16 = 5;

fn outlined(shape: Shape, label: &Label, compartments: &[Label]) -> Size {
    let inset = shape.inset();
    let rows: u16 = compartments.iter().map(|compartment| 1 + compartment.height()).sum();
    Size { width: inner_width(label, compartments) + 2 * (inset.sides + 1), height: label.height() + rows + inset.top + inset.bottom }
}

/// The figure on `rect` in `style`, with its label and compartments when it shows them.
pub(super) fn draw(canvas: &mut Canvas<Paint>, rect: Rect, figure: Figure, label: &Label, compartments: &[Label], style: Style) {
    let border = style.lines(Role::Node);
    match figure {
        Figure::Shape(shape) => draw_outlined(canvas, rect, shape, label, compartments, style),
        Figure::Pointing(ways) => draw_pointing(canvas, rect, ways, label, compartments, style),
        Figure::Symbol(symbol) => canvas.symbol(Point::new(rect.x, rect.y), symbol, border),
        Figure::Junction => {}
        Figure::Bar { .. } if rect.width > 1 => {
            canvas.horizontal(rect.y, rect.x, rect.x + rect.width - 1, LineKind::Heavy, border);
        }
        Figure::Bar { .. } => canvas.vertical(rect.x, rect.y, rect.y + rect.height.saturating_sub(1), LineKind::Heavy, border),
    }
}

/// The fill, the outline, each line of the label centred inside it however wide it stands, and however tall without
/// compartments, then each compartment under a rule, its lines from the left.
fn draw_outlined(canvas: &mut Canvas<Paint>, rect: Rect, shape: Shape, label: &Label, compartments: &[Label], style: Style) {
    if let Some(inside) = style.inside() {
        fill_inside(canvas, rect, inside);
    }
    draw_border(canvas, rect, shape, style);
    if shape == Shape::Cylinder {
        draw_rule(canvas, rect, rect.y + 1, style);
    }
    let inset = shape.inset();
    let (left, width) = (rect.x + inset.sides + 1, inner_width(label, compartments));
    let room = rect.width.saturating_sub(2 * (inset.sides + 1)).max(width);
    let above = if compartments.is_empty() { rect.height.saturating_sub(outlined(shape, label, compartments).height) / 2 } else { 0 };
    for (row, line) in (rect.y + inset.top + above..).zip(label.styled_lines()) {
        let text_width = cell(vt_canvas::text_width(line.text)).min(width);
        line.write(canvas, Point::new(left + (room - text_width) / 2, row), width, style.text());
    }
    for (rule, compartment) in rules(rect, shape, label, compartments).zip(compartments) {
        draw_rule(canvas, rect, rule, style);
        for (row, line) in (rule + 1..).zip(compartment.styled_lines()) {
            line.write(canvas, Point::new(left, row), width, style.text());
        }
    }
}

/// A light line across `rect` on `row`, a cylinder's lid or a compartment's rule: its ends join the border, and the
/// cells between them stand on the fill.
fn draw_rule(canvas: &mut Canvas<Paint>, rect: Rect, row: u16, style: Style) {
    let right = rect.x + rect.width.saturating_sub(1);
    canvas.horizontal(row, rect.x, right, LineKind::Light, style.lines(Role::Node));
    canvas.horizontal(row, rect.x + 1, right.saturating_sub(1), LineKind::Light, style.lines_on_fill(Role::Node));
}

/// Spaces in `paint` on every cell inside the border of `rect`.
fn fill_inside(canvas: &mut Canvas<Paint>, rect: Rect, paint: Paint) {
    let spaces = " ".repeat(usize::from(rect.width.saturating_sub(2)));
    for row in rect.y + 1..(rect.y + rect.height).saturating_sub(1) {
        canvas.text(Point::new(rect.x + 1, row), &spaces, paint);
    }
}

/// The outline of `shape` in the stroke colour; drawn light, so the border is drawn again over it in the line kind the
/// style names, its corners keeping their shape where that kind has one.
fn draw_border(canvas: &mut Canvas<Paint>, rect: Rect, shape: Shape, style: Style) {
    let paint = style.lines(Role::Node);
    canvas.shape(rect, shape, paint);
    let Some(kind) = style.line else { return };
    let (right, bottom) = (rect.x + rect.width.saturating_sub(1), rect.y + rect.height.saturating_sub(1));
    canvas.horizontal(rect.y, rect.x, right, kind, paint);
    canvas.horizontal(bottom, rect.x, right, kind, paint);
    canvas.vertical(rect.x, rect.y, bottom, kind, paint);
    canvas.vertical(right, rect.y, bottom, kind, paint);
}

/// A box, then a head on the middle of each side it points out of, hollow so it is not read as an edge's.
fn draw_pointing(canvas: &mut Canvas<Paint>, rect: Rect, ways: Ways, label: &Label, compartments: &[Label], style: Style) {
    draw_outlined(canvas, rect, Shape::Rectangle, label, compartments, style);
    let sides = [(ways.up, Direction::Up), (ways.right, Direction::Right), (ways.down, Direction::Down), (ways.left, Direction::Left)];
    for (_, side) in sides.into_iter().filter(|(points, _)| *points) {
        canvas.tip(port::middle(rect, side), side, Tip::Triangle, style.lines(Role::Node));
    }
}

/// The rows of the rules above each compartment of a node outlined by `shape` on `rect`: no edge joins its sides there.
pub(super) fn rules<'a>(rect: Rect, shape: Shape, label: &Label, compartments: &'a [Label]) -> impl Iterator<Item = u16> + 'a {
    let first = rect.y + shape.inset().top + label.height();
    compartments.iter().scan(first, |row, compartment| {
        let rule = *row;
        *row += 1 + compartment.height();
        Some(rule)
    })
}

/// Columns past which a compartment's line is cut, so one long member or attribute does not widen the drawing past
/// fitting: as wide as an edge label gets.
const COMPARTMENT_COLUMNS: u16 = 60;

/// Columns between the spaces inside the outline: the widest of the label and the compartments' lines, each at most
/// [`COMPARTMENT_COLUMNS`].
fn inner_width(label: &Label, compartments: &[Label]) -> u16 {
    let lines = compartments.iter().flat_map(|compartment| &compartment.lines);
    let widest = lines.map(|line| cell(vt_canvas::text_width(line)).min(COMPARTMENT_COLUMNS)).max().unwrap_or(0);
    label.width.max(widest)
}

#[cfg(test)]
mod tests {
    use vt_canvas::GlyphSet;

    use super::*;
    use crate::markup::Markup;

    fn drawn(figure: Figure, label: &Label) -> Vec<String> {
        drawn_with(figure, label, &[])
    }

    fn compartment(lines: &[&str]) -> Label {
        Label::stacked(lines.iter().map(|line| Label::as_written(line, Markup::None)))
    }

    fn drawn_with(figure: Figure, label: &Label, compartments: &[Label]) -> Vec<String> {
        let size = size(figure, label, compartments, Direction::Down);
        let mut canvas = Canvas::new(size.width, size.height).unwrap();
        draw(&mut canvas, Rect::new(0, 0, size.width, size.height), figure, label, compartments, Style::default());
        canvas.lines(GlyphSet::Unicode).collect()
    }

    #[test]
    fn a_shape_leaves_a_space_between_its_outline_and_its_label() {
        let label = Label::wrapped("ab", Markup::None);

        let sizes =
            [Shape::Rectangle, Shape::Subroutine, Shape::Cylinder].map(|shape| size(Figure::Shape(shape), &label, &[], Direction::Down));

        assert_eq!(sizes, [Size { width: 6, height: 3 }, Size { width: 8, height: 3 }, Size { width: 6, height: 4 }]);
    }

    #[test]
    fn each_shape_draws_its_outline_around_its_centred_label() {
        let label = Label::wrapped("Cached?<br>yes", Markup::None);

        let drawn: Vec<String> = Shape::ALL.iter().map(|&shape| drawn(Figure::Shape(shape), &label).join("\n")).collect();

        insta::assert_snapshot!(drawn.join("\n\n"));
    }

    #[test]
    fn a_pointing_box_draws_a_hollow_head_in_the_middle_of_each_side_it_points_out_of() {
        let pointing = |ways: Ways| drawn(Figure::Pointing(ways), &Label::wrapped("Yes", Markup::None));

        assert_eq!(pointing(Ways { right: true, ..Ways::default() }), ["┌─────┐", "│ Yes ▻", "└─────┘"]);
        assert_eq!(pointing(Ways { up: true, down: true, left: true, ..Ways::default() }), ["┌──△──┐", "◅ Yes │", "└──▽──┘"]);
    }

    #[test]
    fn a_pointing_box_without_text_is_as_wide_as_a_box_around_one_character() {
        let size = size(Figure::Pointing(Ways { down: true, ..Ways::default() }), &Label::wrapped(" ", Markup::None), &[], Direction::Down);

        assert_eq!(size, Size { width: POINTING_WIDTH, height: 3 });
    }

    #[test]
    fn a_label_stands_in_the_middle_of_a_node_drawn_wider_than_it_needs() {
        let mut canvas = Canvas::new(10, 3).unwrap();

        draw(
            &mut canvas,
            Rect::new(0, 0, 10, 3),
            Figure::Shape(Shape::Rectangle),
            &Label::wrapped("ab", Markup::None),
            &[],
            Style::default(),
        );

        assert_eq!(canvas.lines(GlyphSet::Unicode).nth(1).unwrap(), "│   ab   │");
    }

    #[test]
    fn a_label_line_wider_than_the_label_is_cut() {
        let label = Label { lines: vec!["state-diagram-new-arrow-florbs-and-more".to_owned()], width: 30, markings: Vec::new() };

        assert_eq!(drawn(Figure::Shape(Shape::Rectangle), &label)[1], "│ state-diagram-new-arrow-florb⋯ │");
    }

    #[test]
    fn a_symbol_takes_one_cell_and_a_bar_lies_across_the_flow() {
        let symbol = Figure::Symbol(vt_canvas::Symbol::SmallDot);
        let bar = Figure::Bar { length: 5 };

        let sizes = [
            size(symbol, &Label::default(), &[], Direction::Down),
            size(bar, &Label::default(), &[], Direction::Down),
            size(bar, &Label::default(), &[], Direction::Right),
        ];

        assert_eq!(sizes, [Size { width: 1, height: 1 }, Size { width: 5, height: 1 }, Size { width: 1, height: 5 }]);
        assert_eq!(drawn(bar, &Label::default()), ["━━━━━"]);
    }

    #[test]
    fn compartments_stand_under_rules_their_lines_from_the_left() {
        let compartments = [compartment(&["+int age"]), compartment(&["+swim()", "+quack() bool"])];

        let rows = drawn_with(Figure::Shape(Shape::Rectangle), &Label::wrapped("Duck", Markup::None), &compartments);

        assert_eq!(
            rows,
            [
                "┌───────────────┐",
                "│     Duck      │",
                "├───────────────┤",
                "│ +int age      │",
                "├───────────────┤",
                "│ +swim()       │",
                "│ +quack() bool │",
                "└───────────────┘"
            ]
        );
    }

    #[test]
    fn a_compartment_line_past_sixty_columns_is_cut() {
        let line = format!("+{}", "word ".repeat(13));

        let rows = drawn_with(Figure::Shape(Shape::Rectangle), &Label::wrapped("A", Markup::None), &[compartment(&[&line])]);

        assert_eq!(rows[3], format!("│ +{}wor⋯ │", "word ".repeat(11)));
        assert_eq!(vt_canvas::text_width(&rows[3]), 64);
    }
}
