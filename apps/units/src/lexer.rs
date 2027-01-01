use alloc::{string::String, vec::Vec};

use crate::error::EvalError;

#[derive(Clone, Debug)]
pub enum Token {
    Number(f64),
    Unit(String),
    Plus,
    Minus,
    Multiply,
    Divide,
    Power,
    LeftParenthesis,
    RightParenthesis,
}

pub fn tokenize(expression: &str) -> Result<Vec<Token>, EvalError> {
    let bytes = expression.as_bytes();
    let mut tokens = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        if bytes[position].is_ascii_whitespace() {
            position += 1;
            continue;
        }
        match bytes[position] {
            b'+' => push_single(&mut tokens, Token::Plus, &mut position),
            b'-' => push_single(&mut tokens, Token::Minus, &mut position),
            b'*' => push_single(&mut tokens, Token::Multiply, &mut position),
            b'/' => push_single(&mut tokens, Token::Divide, &mut position),
            b'^' => push_single(&mut tokens, Token::Power, &mut position),
            b'(' => push_single(&mut tokens, Token::LeftParenthesis, &mut position),
            b')' => push_single(&mut tokens, Token::RightParenthesis, &mut position),
            byte if byte.is_ascii_digit() || byte == b'.' => {
                tokens.push(Token::Number(scan_number(expression, &mut position)?));
            }
            byte if byte.is_ascii_alphabetic() => {
                tokens.push(Token::Unit(scan_unit(expression, &mut position)));
            }
            _ => return Err(EvalError::UnknownCharacter),
        }
    }
    Ok(tokens)
}

fn push_single(tokens: &mut Vec<Token>, token: Token, position: &mut usize) {
    tokens.push(token);
    *position += 1;
}

fn scan_number(expression: &str, position: &mut usize) -> Result<f64, EvalError> {
    let bytes = expression.as_bytes();
    let start = *position;
    let mut digits = 0;
    let mut decimal_seen = false;
    while let Some(byte) = bytes.get(*position) {
        if byte.is_ascii_digit() {
            digits += 1;
            *position += 1;
        } else if *byte == b'.' && !decimal_seen {
            decimal_seen = true;
            *position += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return Err(EvalError::InvalidNumber);
    }

    if matches!(bytes.get(*position), Some(b'e' | b'E')) {
        *position += 1;
        if matches!(bytes.get(*position), Some(b'+' | b'-')) {
            *position += 1;
        }
        let exponent_start = *position;
        while bytes.get(*position).is_some_and(u8::is_ascii_digit) {
            *position += 1;
        }
        if exponent_start == *position {
            return Err(EvalError::InvalidNumber);
        }
    }
    let value = librecalc_numeric::parse_float(&expression[start..*position])
        .map_err(|_| EvalError::InvalidNumber)?;
    if f64::is_finite(value) {
        Ok(value)
    } else {
        Err(EvalError::InvalidNumber)
    }
}

fn scan_unit(expression: &str, position: &mut usize) -> String {
    let bytes = expression.as_bytes();
    let start = *position;
    while let Some(byte) = bytes.get(*position) {
        let previous = position
            .checked_sub(1)
            .and_then(|index| bytes.get(index))
            .copied();
        let next = bytes.get(*position + 1).copied();
        let belongs = byte.is_ascii_alphabetic()
            || matches!(byte, b'.' | b'^')
            || (*byte == b'/' && next.is_some_and(|value| value.is_ascii_alphabetic()))
            || (matches!(byte, b'-' | b'+')
                && matches!(previous, Some(b'^') | Some(b'A'..=b'Z') | Some(b'a'..=b'z'))
                && next.is_some_and(|value| value.is_ascii_digit()))
            || (byte.is_ascii_digit()
                && previous.is_some_and(|value| {
                    value.is_ascii_alphabetic() || matches!(value, b'^' | b'-' | b'+' | b'0'..=b'9')
                }));
        if !belongs {
            break;
        }
        *position += 1;
    }
    String::from(&expression[start..*position])
}
