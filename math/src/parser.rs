// SPDX-License-Identifier: GPL-3.0-only
extern crate alloc;
use crate::abi::{ExprId, MathErr};
use crate::arena::{Arena, FuncId, Node};
use alloc::vec::Vec;
use libm::pow;

#[derive(Clone, Debug, PartialEq)]
enum Token<'a> {
    Int(i64),
    Rat(i64, i64),
    Float(f64),
    Ident(&'a str),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Bang,
    LParen,
    RParen,
    Comma,
}

pub fn parse_into(arena: &mut Arena, src: &str) -> Result<ExprId, MathErr> {
    let tokens = tokenize(src)?;
    if tokens.is_empty() {
        return Err(MathErr::Syntax);
    }
    let mut parser = Parser {
        arena,
        tokens: &tokens,
        pos: 0,
    };
    let expr = parser.parse_expr(0)?;
    if parser.pos != parser.tokens.len() {
        return Err(MathErr::Syntax);
    }
    Ok(expr)
}

fn tokenize(src: &str) -> Result<Vec<Token<'_>>, MathErr> {
    let mut out = Vec::with_capacity(32);
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut prev_is_val = false;

    while i < bytes.len() {
        let b = bytes[i];
        if b.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if b.is_ascii_digit() || b == b'.' {
            if prev_is_val {
                if matches!(
                    out.last(),
                    Some(Token::Int(_) | Token::Rat(_, _) | Token::Float(_))
                ) {
                    return Err(MathErr::Syntax);
                }
                out.push(Token::Star);
            }
            let start = i;
            let mut has_dot = false;
            let mut has_exp = false;
            let mut digits = 0usize;
            let mut exponent_digits = 0usize;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    if has_exp {
                        exponent_digits += 1;
                    } else {
                        digits += 1;
                    }
                    i += 1;
                } else if c == b'.' && !has_dot && !has_exp {
                    has_dot = true;
                    i += 1;
                } else if (c == b'E' || c == b'e')
                    && !has_exp
                    && i + 1 < bytes.len()
                    && (bytes[i + 1].is_ascii_digit()
                        || bytes[i + 1] == b'+'
                        || bytes[i + 1] == b'-')
                {
                    has_exp = true;
                    i += 1;
                    if bytes[i] == b'+' || bytes[i] == b'-' {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            if digits == 0 || (has_exp && exponent_digits == 0) {
                return Err(MathErr::Syntax);
            }
            let s = &src[start..i];
            if !has_dot && !has_exp {
                if let Ok(n) = s.parse::<i64>() {
                    out.push(Token::Int(n));
                } else {
                    out.push(Token::Float(parse_f64(s)?));
                }
            } else if !has_exp {
                let dot = s.find('.').unwrap();
                let frac_len = (s.len() - dot - 1) as u32;
                if frac_len <= 9 {
                    let ip: i64 = if dot == 0 {
                        0
                    } else {
                        s[..dot].parse().map_err(|_| MathErr::Syntax)?
                    };
                    let fp: i64 = if frac_len == 0 {
                        0
                    } else {
                        s[dot + 1..].parse().map_err(|_| MathErr::Syntax)?
                    };
                    let den = 10i64.pow(frac_len);
                    if let Some(numerator) =
                        ip.checked_mul(den).and_then(|value| value.checked_add(fp))
                    {
                        out.push(Token::Rat(numerator, den));
                    } else {
                        out.push(Token::Float(parse_f64(s)?));
                    }
                } else {
                    out.push(Token::Float(parse_f64(s)?));
                }
            } else {
                out.push(Token::Float(parse_f64(s)?));
            }
            prev_is_val = true;
        } else if b.is_ascii_alphabetic() || b == b'_' {
            if prev_is_val {
                out.push(Token::Star);
            }
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let ident = &src[start..i];
            let known_identifier =
                FuncId::from_name(ident).is_some() || matches!(ident, "Ans" | "u_n" | "u_nm1");
            if !known_identifier && ident.bytes().any(|byte| byte.is_ascii_digit()) {
                let mut piece_start = start;
                let mut piece_is_digit = bytes[piece_start].is_ascii_digit();
                for piece_end in (start + 1)..=i {
                    let at_end = piece_end == i;
                    let next_is_digit = !at_end && bytes[piece_end].is_ascii_digit();
                    if at_end || next_is_digit != piece_is_digit {
                        if piece_is_digit {
                            let number = &src[piece_start..piece_end];
                            if let Ok(value) = number.parse::<i64>() {
                                out.push(Token::Int(value));
                            } else {
                                out.push(Token::Float(parse_f64(number)?));
                            }
                        } else {
                            out.push(Token::Ident(&src[piece_start..piece_end]));
                        }
                        prev_is_val = true;
                        if !at_end {
                            out.push(Token::Star);
                            piece_start = piece_end;
                            piece_is_digit = next_is_digit;
                        }
                    }
                }
            } else {
                out.push(Token::Ident(ident));
                prev_is_val = true;
            }
        } else if src[i..].starts_with('π') {
            if prev_is_val {
                out.push(Token::Star);
            }
            out.push(Token::Ident("pi"));
            i += 'π'.len_utf8();
            prev_is_val = true;
        } else if src[i..].starts_with('√') {
            if prev_is_val {
                out.push(Token::Star);
            }
            out.push(Token::Ident("sqrt"));
            i += '√'.len_utf8();
            prev_is_val = false;
        } else {
            match b {
                b'+' => {
                    out.push(Token::Plus);
                    prev_is_val = false;
                }
                b'-' => {
                    out.push(Token::Minus);
                    prev_is_val = false;
                }
                b'*' => {
                    out.push(Token::Star);
                    prev_is_val = false;
                }
                b'/' => {
                    out.push(Token::Slash);
                    prev_is_val = false;
                }
                b'^' => {
                    out.push(Token::Caret);
                    prev_is_val = false;
                }
                b'!' => {
                    out.push(Token::Bang);
                    prev_is_val = true;
                }
                b'(' => {
                    if prev_is_val {
                        if !matches!(out.last(), Some(Token::Ident(id)) if FuncId::from_name(id).is_some())
                        {
                            out.push(Token::Star);
                        }
                    }
                    out.push(Token::LParen);
                    prev_is_val = false;
                }
                b')' => {
                    out.push(Token::RParen);
                    prev_is_val = true;
                }
                b',' => {
                    out.push(Token::Comma);
                    prev_is_val = false;
                }
                _ => return Err(MathErr::Syntax),
            }
            i += 1;
        }
    }
    Ok(out)
}

fn parse_f64(s: &str) -> Result<f64, MathErr> {
    let mut parts = s.split(|c| c == 'E' || c == 'e');
    let mant = parts.next().ok_or(MathErr::Syntax)?;
    let exp: i32 = parts
        .next()
        .map(|value| value.parse().map_err(|_| MathErr::Syntax))
        .transpose()?
        .unwrap_or(0);
    if parts.next().is_some() {
        return Err(MathErr::Syntax);
    }
    let mut m_parts = mant.split('.');
    let int_s = m_parts.next().unwrap_or("0");
    let frac_s = m_parts.next().unwrap_or("");
    let int_v: f64 = if int_s.is_empty() {
        0.0
    } else {
        int_s.parse::<i64>().map_err(|_| MathErr::Syntax)? as f64
    };
    let mut frac_v = 0.0;
    let mut div = 10.0;
    for b in frac_s.bytes() {
        if !b.is_ascii_digit() {
            return Err(MathErr::Syntax);
        }
        frac_v += (b - b'0') as f64 / div;
        div *= 10.0;
    }
    Ok((int_v + frac_v) * pow(10.0, exp as f64))
}

struct Parser<'a, 'b> {
    arena: &'a mut Arena,
    tokens: &'b [Token<'b>],
    pos: usize,
}

impl<'a, 'b> Parser<'a, 'b> {
    fn peek(&self) -> Option<&Token<'b>> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token<'b>> {
        let tok = self.tokens.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn parse_expr(&mut self, min_bp: u8) -> Result<ExprId, MathErr> {
        let mut lhs = self.parse_prefix()?;

        loop {
            if matches!(self.peek(), Some(Token::Bang)) {
                self.next();
                lhs = self.arena.push(Node::Fact(lhs));
                continue;
            }
            let (l_bp, r_bp) = match self.peek() {
                Some(Token::Plus | Token::Minus) => (1, 2),
                Some(Token::Star | Token::Slash) => (3, 4),
                Some(Token::Caret) => (6, 5), // Associatif à droite
                _ => break,
            };
            if l_bp < min_bp {
                break;
            }
            let op = self.next().unwrap();
            let rhs = self.parse_expr(r_bp)?;
            lhs = match op {
                Token::Plus => self.arena.push(Node::Add(lhs, rhs)),
                Token::Minus => self.arena.push(Node::Sub(lhs, rhs)),
                Token::Star => self.arena.push(Node::Mul(lhs, rhs)),
                Token::Slash => self.arena.push(Node::Div(lhs, rhs)),
                Token::Caret => self.arena.push(Node::Pow(lhs, rhs)),
                _ => unreachable!(),
            };
        }
        Ok(lhs)
    }

    fn parse_prefix(&mut self) -> Result<ExprId, MathErr> {
        match self.next().ok_or(MathErr::Syntax)? {
            Token::Int(n) => Ok(self.arena.push(Node::Int(n))),
            Token::Rat(n, d) => Ok(self.arena.push(Node::Rational(n, d))),
            Token::Float(x) => Ok(self.arena.push(Node::Float(x))),
            Token::Plus => self.parse_expr(4),
            Token::Minus => {
                let rhs = self.parse_expr(4)?;
                Ok(self.arena.push(Node::Neg(rhs)))
            }
            Token::LParen => {
                let inner = self.parse_expr(0)?;
                if !matches!(self.next(), Some(Token::RParen)) {
                    return Err(MathErr::Syntax);
                }
                Ok(inner)
            }
            Token::Ident(id) => {
                if let Some(func) = FuncId::from_name(id) {
                    if !matches!(self.next(), Some(Token::LParen)) {
                        // Permet d'écrire "√4" sans parenthèses
                        if func == FuncId::Sqrt {
                            let arg = self.parse_expr(5)?;
                            return Ok(self.arena.push(Node::Call(func, alloc::vec![arg])));
                        }
                        return Err(MathErr::Syntax);
                    }
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_expr(0)?);
                            if matches!(self.peek(), Some(Token::Comma)) {
                                self.next();
                            } else {
                                break;
                            }
                        }
                    }
                    if !matches!(self.next(), Some(Token::RParen)) {
                        return Err(MathErr::Syntax);
                    }
                    Ok(self.arena.push(Node::Call(func, args)))
                } else {
                    match id {
                        "pi" | "PI" => Ok(self.arena.push(Node::ConstPi)),
                        "e" => Ok(self.arena.push(Node::ConstE)),
                        "i" => Ok(self.arena.push(Node::ConstI)),
                        _ => self.arena.var_node(id),
                    }
                }
            }
            _ => Err(MathErr::Syntax),
        }
    }
}
