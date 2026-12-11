// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec::Vec;
use graphite_ui::{Command, Font, Shape, text_size};
use librecalc_abi::Rect;

use super::{Item, Kind, Row};

pub struct Style {
    pub text: u16,
    pub faint: u16,
    pub accent: u16,
    /// `*` is × in input and ·, or implicit as in `2x`, in results.
    pub input: bool,
}

/// Width, height, drawing commands from the top-left corner, and caret x-coordinate.
pub type Drawing = (i16, i16, Vec<Command>, i16);

pub fn draw(row: &Row, cursor: Option<(&[(usize, usize)], usize)>, style: &Style) -> Drawing {
    let mut laid = lay(row, Font::Body, cursor, style, false);
    for shape in &mut laid.shapes {
        shape.rect.y += laid.above;
    }
    (
        laid.width + 1,
        laid.above + laid.below,
        laid.shapes,
        laid.caret.unwrap_or(0),
    )
}

/// Shapes measured from the math axis, on which fraction bars sit.
#[derive(Default)]
struct Laid {
    width: i16,
    above: i16,
    below: i16,
    shapes: Vec<Command>,
    caret: Option<i16>,
}

impl Laid {
    fn put(&mut self, part: Laid, x: i16, y: i16) {
        self.shapes.extend(part.shapes.into_iter().map(|mut shape| {
            shape.rect.x += x;
            shape.rect.y += y;
            shape
        }));
        self.caret = self.caret.or(part.caret.map(|caret| caret + x));
        self.above = self.above.max(part.above - y);
        self.below = self.below.max(part.below + y);
    }

    fn fill(&mut self, x: i16, y: i16, width: i16, height: i16, color: u16) {
        let rect = Rect {
            x,
            y,
            width,
            height,
        };
        let shape = Shape::Fill {
            radius: 0,
            alpha: 255,
        };
        self.shapes.push(Command {
            rect,
            clip: rect,
            color,
            shape,
        });
    }

    fn line(&mut self, (x0, y0): (i16, i16), (x1, y1): (i16, i16), color: u16) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for step in 0..=steps {
            self.fill(
                x0 + (x1 - x0) * step / steps,
                y0 + (y1 - y0) * step / steps,
                1,
                1,
                color,
            );
        }
    }

    fn text(&mut self, character: char, x: i16, font: Font, color: u16) -> i16 {
        let mut buffer = [0; 4];
        let size = text_size(character.encode_utf8(&mut buffer), font);
        let rect = Rect {
            x,
            y: -size.height / 2,
            ..size
        };
        self.shapes.push(Command {
            rect,
            clip: rect,
            color,
            shape: Shape::Text(character.into(), font),
        });
        size.width
    }
}

fn lay(
    row: &[Item],
    font: Font,
    cursor: Option<(&[(usize, usize)], usize)>,
    style: &Style,
    boxed: bool,
) -> Laid {
    let line = text_size("", font).height;
    let mut laid = Laid {
        above: line / 2,
        below: line - line / 2,
        ..Laid::default()
    };
    let here = cursor.and_then(|(path, pos)| path.is_empty().then_some(pos));
    let mut beside = line / 2;
    for (index, item) in row.iter().enumerate() {
        if here == Some(index) {
            laid.caret = Some(laid.width);
        }
        let inner = cursor.and_then(|(path, pos)| match path {
            [(item, slot), rest @ ..] if *item == index => Some((*slot, (rest, pos))),
            _ => None,
        });
        let inside = |slot: usize| inner.filter(|inner| inner.0 == slot).map(|inner| inner.1);
        let (part, y) = match item {
            Item::Char(character) => (lay_character(row, index, *character, font, style), 0),
            Item::Node(kind, boxes) => lay_node(*kind, boxes, font, inside, style, line, beside),
        };
        if !matches!(item, Item::Node(Kind::Power, _)) {
            beside = part.above;
        }
        let x = laid.width;
        laid.width += part.width;
        laid.put(part, x, y);
    }
    finish_row(row, here, boxed, style, line, &mut laid);
    laid
}

fn lay_character(row: &[Item], index: usize, character: char, font: Font, style: &Style) -> Laid {
    let line = text_size("", font).height;
    let mut part = Laid {
        above: line / 2,
        below: line - line / 2,
        ..Laid::default()
    };
    let previous = index.checked_sub(1).and_then(|position| row.get(position));
    let next = row.get(index + 1);
    let shown = match character {
        '-' => '−',
        '*' if style.input => '×',
        '*' => implicit_multiplication(previous, next),
        character => character,
    };
    let padding = i16::from(index > 0 && "+−×·=<>≈≤≥≠".contains(shown)) * 3;
    if shown != '\0' {
        part.width = part.text(shown, padding, font, style.text) + 2 * padding;
    }
    if shown == ',' {
        part.width += 3;
    }
    part
}

fn implicit_multiplication(previous: Option<&Item>, next: Option<&Item>) -> char {
    match (previous, next) {
        (Some(Item::Char(a)), Some(Item::Char(b))) if a.is_ascii_digit() && b.is_ascii_digit() => {
            '×'
        }
        (Some(Item::Char(a)), Some(Item::Char(b))) if a.is_ascii_digit() && b.is_alphabetic() => {
            '\0'
        }
        (Some(Item::Char(a)), Some(Item::Node(kind, _)))
            if a.is_ascii_digit() && *kind != Kind::Fraction =>
        {
            '\0'
        }
        _ => '·',
    }
}

fn lay_node<'a>(
    kind: Kind,
    rows: &[Row],
    font: Font,
    inside: impl Fn(usize) -> Option<(&'a [(usize, usize)], usize)>,
    style: &Style,
    line: i16,
    beside: i16,
) -> (Laid, i16) {
    let small = |slot| match kind {
        Kind::Power | Kind::Root if slot == 0 => Font::Small,
        _ => font,
    };
    let mut boxes: Vec<Laid> = (0..rows.len())
        .map(|slot| lay(&rows[slot], small(slot), inside(slot), style, true))
        .collect();
    let content = boxes.pop().unwrap();
    match kind {
        Kind::Fraction => (lay_fraction(boxes.pop().unwrap(), content, style), 0),
        Kind::Power => {
            let y = line / 2 - beside - content.below;
            let mut part = Laid {
                width: content.width + 1,
                ..Laid::default()
            };
            part.put(content, 1, 0);
            (part, y)
        }
        Kind::Sqrt | Kind::Root => (lay_root(kind, boxes.pop(), content, style), 0),
        Kind::Abs => (lay_absolute(content, style), 0),
        Kind::Paren(closed) => (lay_parentheses(content, closed, font, style), 0),
    }
}

fn lay_fraction(numerator: Laid, denominator: Laid, style: &Style) -> Laid {
    let mut part = Laid::default();
    let width = numerator.width.max(denominator.width) + 4;
    let numerator_position = ((width - numerator.width) / 2, -2 - numerator.below);
    let denominator_position = ((width - denominator.width) / 2, 3 + denominator.above);
    part.fill(1, 0, width - 2, 1, style.text);
    part.put(numerator, numerator_position.0, numerator_position.1);
    part.put(denominator, denominator_position.0, denominator_position.1);
    part.width = width;
    part
}

fn lay_root(kind: Kind, degree: Option<Laid>, content: Laid, style: &Style) -> Laid {
    let mut part = Laid::default();
    let x = degree
        .as_ref()
        .map_or(0, |degree| (degree.width - 3).max(0));
    let top = -content.above - 3;
    let bottom = content.below + 1;
    part.line((x + 1, bottom - 4), (x + 3, bottom), style.text);
    part.line((x + 3, bottom), (x + 7, top), style.text);
    part.fill(x + 7, top, content.width + 2, 1, style.text);
    if kind == Kind::Root
        && let Some(degree) = degree
    {
        let y = bottom - 6 - degree.below;
        part.put(degree, 0, y);
    }
    part.width = x + 9 + content.width;
    part.put(content, x + 8, 0);
    part.above = part.above.max(-top);
    part.below = part.below.max(bottom + 1);
    part
}

fn lay_absolute(content: Laid, style: &Style) -> Laid {
    let mut part = Laid::default();
    let top = -content.above;
    let bottom = content.below;
    part.fill(1, top, 1, bottom - top, style.text);
    part.fill(content.width + 4, top, 1, bottom - top, style.text);
    part.width = content.width + 6;
    part.put(content, 3, 0);
    part
}

fn lay_parentheses(content: Laid, closed: bool, font: Font, style: &Style) -> Laid {
    let mut part = Laid::default();
    let top = -content.above;
    let bottom = content.below;
    let close_color = if closed { style.text } else { style.faint };
    let x = if bottom - top <= text_size("", font).height + 2 {
        let x = part.text('(', 0, font, style.text);
        part.text(')', x + content.width, font, close_color);
        x
    } else {
        let right = content.width + 7;
        part.line((3, top), (1, top + 3), style.text);
        part.fill(1, top + 3, 1, bottom - top - 6, style.text);
        part.line((1, bottom - 3), (3, bottom), style.text);
        part.line((right - 3, top), (right - 1, top + 3), close_color);
        part.fill(right - 1, top + 3, 1, bottom - top - 6, close_color);
        part.line((right - 1, bottom - 3), (right - 3, bottom), close_color);
        4
    };
    part.width = content.width + 2 * x;
    part.put(content, x, 0);
    part
}

fn finish_row(
    row: &[Item],
    here: Option<usize>,
    boxed: bool,
    style: &Style,
    line: i16,
    laid: &mut Laid,
) {
    if here == Some(row.len()) {
        laid.caret = Some(laid.width);
    }
    if row.is_empty() && boxed {
        laid.fill(1, -(line - 6) / 2, 7, line - 6, style.faint);
        if let Some(Command { shape, .. }) = laid.shapes.last_mut() {
            *shape = Shape::Outline {
                radius: 1,
                alpha: 255,
            };
        }
        laid.width = 9;
    }
    if let (Some(_), Some(x)) = (here, laid.caret) {
        laid.fill(x, -line / 2, 1, line, style.accent);
    }
}
