// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec::Vec;

mod layout;
mod model;
mod parse;

pub use layout::{Drawing, Style, draw};
pub use parse::parse;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Fraction,
    Power,
    Sqrt,
    Root,
    Abs,
    Paren(bool),
}

#[derive(Clone)]
pub enum Item {
    Char(char),
    Node(Kind, Vec<Row>),
}

pub type Row = Vec<Item>;

#[derive(Default)]
pub struct Editor {
    pub root: Row,
    path: Vec<(usize, usize)>,
    pos: usize,
}

pub(super) fn at<'a>(mut row: &'a mut Row, path: &[(usize, usize)]) -> &'a mut Row {
    for &(item, slot) in path {
        let Item::Node(_, boxes) = &mut row[item] else {
            unreachable!()
        };
        row = &mut boxes[slot];
    }
    row
}

/// Where the operand ending at `pos` starts. Operators and separators delimit it.
pub(super) fn operand_start(row: &[Item], pos: usize) -> usize {
    row[..pos]
        .iter()
        .rposition(|item| matches!(item, Item::Char(c) if "+-*×·=,;:<>[".contains(*c)))
        .map_or(0, |index| index + 1)
}
