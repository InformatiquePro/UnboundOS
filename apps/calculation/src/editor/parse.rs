// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec;
use core::iter::Peekable;

use super::{Item, Kind, Row, operand_start};

/// Reads math-library text (`1/2·√3`, `x^(2)`, `root(3,x)`...) into a display row.
pub fn parse(text: &str) -> Row {
    fn group(characters: &mut impl Iterator<Item = char>) -> Row {
        let mut row = Row::new();
        while let Some(character) = characters.next() {
            match character {
                '(' => row.push(Item::Node(Kind::Paren(true), vec![group(characters)])),
                ')' => break,
                ' ' => {}
                character => row.push(Item::Char(character)),
            }
        }
        row
    }
    build(group(&mut text.chars()))
}

fn build(row: Row) -> Row {
    let mut items = row
        .into_iter()
        .map(|item| match item {
            Item::Node(kind, boxes) => Item::Node(kind, boxes.into_iter().map(build).collect()),
            item => item,
        })
        .peekable();
    let mut output = Row::new();
    while let Some(item) = items.next() {
        match item {
            Item::Char('/') => {
                let start = operand_start(&output, output.len());
                let numerator = unwrap(output.drain(start..).collect());
                output.push(Item::Node(
                    Kind::Fraction,
                    vec![numerator, atom(&mut items)],
                ));
            }
            Item::Char('^') => output.push(Item::Node(Kind::Power, vec![atom(&mut items)])),
            Item::Char('√') => output.push(Item::Node(Kind::Sqrt, vec![atom(&mut items)])),
            Item::Node(Kind::Paren(_), mut boxes) => {
                push_parenthesized(&mut output, boxes.remove(0));
            }
            item => output.push(item),
        }
    }
    output
}

fn push_parenthesized(output: &mut Row, content: Row) {
    let function = ["sqrt", "abs", "root"].into_iter().find(|name| {
        let start = output.len().wrapping_sub(name.len());
        output.get(start..).is_some_and(|end| {
            end.iter()
                .zip(name.chars())
                .all(|(item, character)| matches!(item, Item::Char(c) if *c == character))
        }) && !matches!(
            output.get(start.wrapping_sub(1)),
            Some(Item::Char(character)) if character.is_alphabetic()
        )
    });
    let Some(function) = function else {
        output.push(Item::Node(Kind::Paren(true), vec![content]));
        return;
    };
    output.truncate(output.len() - function.len());
    output.push(match function {
        "sqrt" => Item::Node(Kind::Sqrt, vec![content]),
        "abs" => Item::Node(Kind::Abs, vec![content]),
        _ => root_node(content),
    });
}

fn root_node(content: Row) -> Item {
    let comma = content
        .iter()
        .position(|item| matches!(item, Item::Char(',')));
    let mut index = content;
    let radicand = comma.map_or(Row::new(), |comma| {
        let radicand = index.split_off(comma + 1);
        index.pop();
        radicand
    });
    Item::Node(Kind::Root, vec![index, radicand])
}

/// Turns `(x)` into `x` when an atom does not need its grouping box.
fn unwrap(row: Row) -> Row {
    match <[Item; 1]>::try_from(row) {
        Ok([Item::Node(Kind::Paren(_), mut boxes)]) => boxes.remove(0),
        Ok(item) => item.into(),
        Err(row) => row,
    }
}

/// Reads the atom after `/`, `^` or `√`, including signs, calls, powers and factorials.
fn atom(items: &mut Peekable<impl Iterator<Item = Item>>) -> Row {
    let mut output = Row::new();
    if matches!(items.peek(), Some(Item::Char('-'))) {
        output.extend(items.next());
    }
    match items.next() {
        Some(Item::Node(Kind::Paren(_), mut boxes)) if output.is_empty() => {
            output = boxes.remove(0);
        }
        Some(Item::Char('√')) => output.push(Item::Node(Kind::Sqrt, vec![atom(items)])),
        Some(Item::Char(character)) if character.is_alphanumeric() || character == '.' => {
            let digits = character.is_ascii_digit() || character == '.';
            output.push(Item::Char(character));
            while let Some(Item::Char(character)) = items.peek() {
                let more = if digits {
                    character.is_ascii_digit() || *character == '.'
                } else {
                    character.is_alphanumeric()
                };
                if !more {
                    break;
                }
                output.extend(items.next());
            }
            if !digits && matches!(items.peek(), Some(Item::Node(Kind::Paren(_), _))) {
                output.extend(items.next());
            }
        }
        item => output.extend(item),
    }
    loop {
        match items.peek() {
            Some(Item::Char('^')) => {
                items.next();
                output.push(Item::Node(Kind::Power, vec![atom(items)]));
            }
            Some(Item::Char('!')) => output.extend(items.next()),
            _ => return output,
        }
    }
}
