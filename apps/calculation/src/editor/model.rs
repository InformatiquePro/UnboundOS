// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::{Drawing, Editor, Item, Kind, Row, Style, at, operand_start, parse};

impl Editor {
    pub fn from(text: &str) -> Self {
        let root = parse(text);
        Self {
            pos: root.len(),
            root,
            path: Vec::new(),
        }
    }

    pub fn text(&self) -> String {
        let mut output = String::new();
        write_row(&self.root, &mut output);
        output
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    pub fn before(&mut self) -> Option<char> {
        let pos = self.pos.checked_sub(1)?;
        match at(&mut self.root, &self.path)[pos] {
            Item::Char(character) => Some(character),
            Item::Node(..) => None,
        }
    }

    fn kind(&mut self, depth: usize) -> Kind {
        let (item, _) = self.path[depth];
        match at(&mut self.root, &self.path[..depth])[item] {
            Item::Node(kind, _) => kind,
            Item::Char(_) => unreachable!(),
        }
    }

    fn enter(&mut self, item: usize, slot: usize, end: bool) {
        self.path.push((item, slot));
        self.pos = if end {
            at(&mut self.root, &self.path).len()
        } else {
            0
        };
    }

    /// Inserts an empty structure and puts the cursor in one of its boxes.
    pub fn node(&mut self, kind: Kind, slot: usize) {
        let box_count = if matches!(kind, Kind::Fraction | Kind::Root) {
            2
        } else {
            1
        };
        let pos = self.pos;
        at(&mut self.root, &self.path).insert(pos, Item::Node(kind, vec![Row::new(); box_count]));
        self.enter(pos, slot, false);
    }

    pub fn type_str(&mut self, text: &str) {
        text.chars().for_each(|character| self.type_char(character));
    }

    pub fn type_char(&mut self, character: char) {
        let pos = self.pos;
        let row = at(&mut self.root, &self.path);
        match character {
            '/' => {
                let start = operand_start(row, pos);
                let numerator: Row = row.drain(start..pos).collect();
                let slot = usize::from(!numerator.is_empty());
                row.insert(
                    start,
                    Item::Node(Kind::Fraction, vec![numerator, Row::new()]),
                );
                self.enter(start, slot, false);
            }
            '^' => self.node(Kind::Power, 0),
            '√' => self.node(Kind::Sqrt, 0),
            '|' => self.node(Kind::Abs, 0),
            '(' => self.node(Kind::Paren(false), 0),
            ')' => self.close_parenthesis(),
            character => {
                row.insert(pos, Item::Char(character));
                self.pos += 1;
            }
        }
    }

    fn close_parenthesis(&mut self) {
        let Some(depth) = (0..self.path.len())
            .rev()
            .find(|&depth| matches!(self.kind(depth), Kind::Paren(_)))
        else {
            return;
        };
        let (item, _) = self.path[depth];
        self.path.truncate(depth);
        if let Item::Node(kind, _) = &mut at(&mut self.root, &self.path)[item] {
            *kind = Kind::Paren(true);
        }
        self.pos = item + 1;
    }

    pub fn left(&mut self) {
        let Some(pos) = self.pos.checked_sub(1) else {
            if let Some((item, slot)) = self.path.pop() {
                match slot {
                    0 => self.pos = item,
                    _ => self.enter(item, slot - 1, true),
                }
            }
            return;
        };
        let last_box = match &at(&mut self.root, &self.path)[pos] {
            Item::Node(_, boxes) => Some(boxes.len() - 1),
            Item::Char(_) => None,
        };
        match last_box {
            Some(slot) => self.enter(pos, slot, true),
            None => self.pos = pos,
        }
    }

    pub fn right(&mut self) {
        let pos = self.pos;
        match at(&mut self.root, &self.path).get(pos) {
            Some(Item::Node(..)) => self.enter(pos, 0, false),
            Some(Item::Char(_)) => self.pos += 1,
            None => {
                let Some((item, slot)) = self.path.pop() else {
                    return;
                };
                match &at(&mut self.root, &self.path)[item] {
                    Item::Node(_, boxes) if slot + 1 < boxes.len() => {
                        self.enter(item, slot + 1, false);
                    }
                    _ => self.pos = item + 1,
                }
            }
        }
    }

    pub fn home(&mut self, end: bool) {
        self.path.clear();
        self.pos = if end { self.root.len() } else { 0 };
    }

    /// Moves vertically inside the expression, returning false at its boundary.
    pub fn vertical(&mut self, up: bool) -> bool {
        for depth in (0..self.path.len()).rev() {
            let (item, slot) = self.path[depth];
            let destination = match (self.kind(depth), slot, up) {
                (Kind::Fraction | Kind::Root, 1, true) => 0,
                (Kind::Fraction | Kind::Root, 0, false) => 1,
                (Kind::Power, 0, false) => {
                    self.path.truncate(depth);
                    self.pos = item + 1;
                    return true;
                }
                _ => continue,
            };
            let end = self.pos > 0;
            self.path.truncate(depth);
            self.enter(item, destination, end);
            return true;
        }
        self.enter_adjacent_power(up)
    }

    fn enter_adjacent_power(&mut self, up: bool) -> bool {
        let pos = self.pos;
        let row = at(&mut self.root, &self.path);
        let power = [pos, pos.wrapping_sub(1)]
            .into_iter()
            .find(|&index| matches!(row.get(index), Some(Item::Node(Kind::Power, _))));
        match power {
            Some(index) if up => {
                self.enter(index, 0, index < pos);
                true
            }
            _ => false,
        }
    }

    pub fn backspace(&mut self) {
        let pos = self.pos;
        let row = at(&mut self.root, &self.path);
        if pos > 0 {
            if matches!(&row[pos - 1], Item::Node(_, boxes) if boxes.iter().any(|b| !b.is_empty()))
            {
                self.left();
            } else {
                row.remove(pos - 1);
                self.pos -= 1;
            }
            return;
        }
        let Some((item, slot)) = self.path.pop() else {
            return;
        };
        let row = at(&mut self.root, &self.path);
        let Item::Node(_, boxes) = row.remove(item) else {
            unreachable!()
        };
        self.pos = item + boxes[..slot].iter().map(Vec::len).sum::<usize>();
        row.splice(item..item, boxes.into_iter().flatten());
    }

    pub fn draw(&self, style: &Style) -> Drawing {
        super::draw(&self.root, Some((&self.path, self.pos)), style)
    }
}

fn write_row(row: &[Item], output: &mut String) {
    for (index, item) in row.iter().enumerate() {
        let (kind, boxes) = match item {
            Item::Char(character) => {
                output.push(*character);
                continue;
            }
            Item::Node(kind, boxes) => (*kind, boxes),
        };
        let wrap = kind == Kind::Fraction
            && matches!(
                row.get(index + 1),
                Some(Item::Node(Kind::Power, _) | Item::Char('!'))
            );
        let (open, separator) = match kind {
            Kind::Fraction => ("(", ")/("),
            Kind::Power => ("^(", ""),
            Kind::Sqrt => ("√(", ""),
            Kind::Root => ("root(", ","),
            Kind::Abs => ("abs(", ""),
            Kind::Paren(_) => ("(", ""),
        };
        output.push_str(if wrap { "((" } else { open });
        for (slot, row) in boxes.iter().enumerate() {
            if slot > 0 {
                output.push_str(separator);
            }
            write_row(row, output);
        }
        output.push_str(if wrap { "))" } else { ")" });
    }
}
