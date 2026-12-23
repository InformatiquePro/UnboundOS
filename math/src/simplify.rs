// SPDX-License-Identifier: GPL-3.0-only
extern crate alloc;
use crate::abi::{ExprId, MathErr};
use crate::arena::{Arena, FuncId, Node};
use alloc::vec::Vec;

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }
    let shift = (a | b).trailing_zeros();
    a >>= a.trailing_zeros();
    loop {
        b >>= b.trailing_zeros();
        if a > b {
            core::mem::swap(&mut a, &mut b);
        }
        b -= a;
        if b == 0 {
            break;
        }
    }
    a << shift
}

pub fn make_rat(arena: &mut Arena, mut n: i64, mut d: i64) -> ExprId {
    if d == 0 {
        return arena.push(Node::Float(f64::NAN));
    }
    if n == 0 {
        return arena.push(Node::Int(0));
    }
    if d < 0 {
        let (Some(normalized_n), Some(normalized_d)) = (n.checked_neg(), d.checked_neg()) else {
            return arena.push(Node::Float((n as f64) / (d as f64)));
        };
        n = normalized_n;
        d = normalized_d;
    }
    let g = gcd_u64(n.unsigned_abs(), d.unsigned_abs()) as i64;
    n /= g;
    d /= g;
    if d == 1 {
        arena.push(Node::Int(n))
    } else {
        arena.push(Node::Rational(n, d))
    }
}

pub fn simplify_node(arena: &mut Arena, id: ExprId) -> Result<ExprId, MathErr> {
    let node = arena.get(id).cloned().ok_or(MathErr::Syntax)?;
    match node {
        Node::Rational(n, d) => Ok(make_rat(arena, n, d)),
        Node::Neg(a) => {
            let sa = simplify_node(arena, a)?;
            match arena.get(sa).cloned() {
                Some(Node::Int(0)) => Ok(sa),
                Some(Node::Int(n)) => Ok(match n.checked_neg() {
                    Some(nn) => arena.push(Node::Int(nn)),
                    None => arena.push(Node::Float(-(n as f64))),
                }),
                Some(Node::Rational(n, d)) => Ok(match n.checked_neg() {
                    Some(value) => make_rat(arena, value, d),
                    None => arena.push(Node::Float(-(n as f64) / (d as f64))),
                }),
                Some(Node::Float(x)) => Ok(arena.push(Node::Float(-x))),
                Some(Node::Neg(inner)) => Ok(inner),
                _ => Ok(arena.push(Node::Neg(sa))),
            }
        }
        Node::Add(a, b) => {
            let (sa, sb) = (simplify_node(arena, a)?, simplify_node(arena, b)?);
            if is_zero(arena, sa) {
                return Ok(sb);
            }
            if is_zero(arena, sb) {
                return Ok(sa);
            }
            if let (Some((n1, d1)), Some((n2, d2))) = (as_rat(arena, sa), as_rat(arena, sb)) {
                if let (Some(x), Some(y), Some(d)) =
                    (n1.checked_mul(d2), n2.checked_mul(d1), d1.checked_mul(d2))
                {
                    if let Some(n) = x.checked_add(y) {
                        return Ok(make_rat(arena, n, d));
                    }
                }
            }
            if nodes_equal(arena, sa, sb) {
                let two = arena.push(Node::Int(2));
                return Ok(arena.push(Node::Mul(two, sa)));
            }
            Ok(arena.push(Node::Add(sa, sb)))
        }
        Node::Sub(a, b) => {
            let (sa, sb) = (simplify_node(arena, a)?, simplify_node(arena, b)?);
            if is_zero(arena, sb) {
                return Ok(sa);
            }
            if nodes_equal(arena, sa, sb) {
                return Ok(arena.push(Node::Int(0)));
            }
            if is_zero(arena, sa) {
                let neg_b = arena.push(Node::Neg(sb));
                return simplify_node(arena, neg_b);
            }
            if let (Some((n1, d1)), Some((n2, d2))) = (as_rat(arena, sa), as_rat(arena, sb)) {
                if let (Some(x), Some(y), Some(d)) =
                    (n1.checked_mul(d2), n2.checked_mul(d1), d1.checked_mul(d2))
                {
                    if let Some(n) = x.checked_sub(y) {
                        return Ok(make_rat(arena, n, d));
                    }
                }
            }
            Ok(arena.push(Node::Sub(sa, sb)))
        }
        Node::Mul(a, b) => {
            let (sa, sb) = (simplify_node(arena, a)?, simplify_node(arena, b)?);
            if is_zero(arena, sa) || is_zero(arena, sb) {
                return Ok(arena.push(Node::Int(0)));
            }
            if is_one(arena, sa) {
                return Ok(sb);
            }
            if is_one(arena, sb) {
                return Ok(sa);
            }
            if let (Some((n1, d1)), Some((n2, d2))) = (as_rat(arena, sa), as_rat(arena, sb)) {
                let g1 = gcd_u64(n1.unsigned_abs(), d2.unsigned_abs()) as i64;
                let g2 = gcd_u64(n2.unsigned_abs(), d1.unsigned_abs()) as i64;
                if let (Some(n), Some(d)) = (
                    (n1 / g1).checked_mul(n2 / g2),
                    (d1 / g2).checked_mul(d2 / g1),
                ) {
                    return Ok(make_rat(arena, n, d));
                }
            }
            Ok(arena.push(Node::Mul(sa, sb)))
        }
        Node::Div(a, b) => {
            let (sa, sb) = (simplify_node(arena, a)?, simplify_node(arena, b)?);
            if is_zero(arena, sb) {
                return Ok(arena.push(Node::Float(f64::NAN)));
            }
            if is_zero(arena, sa) {
                return Ok(arena.push(Node::Int(0)));
            }
            if is_one(arena, sb) {
                return Ok(sa);
            }
            if nodes_equal(arena, sa, sb) {
                return Ok(arena.push(Node::Int(1)));
            }
            if let (Some((n1, d1)), Some((n2, d2))) = (as_rat(arena, sa), as_rat(arena, sb)) {
                let g1 = gcd_u64(n1.unsigned_abs(), n2.unsigned_abs()) as i64;
                let g2 = gcd_u64(d2.unsigned_abs(), d1.unsigned_abs()) as i64;
                if let (Some(n), Some(d)) = (
                    (n1 / g1).checked_mul(d2 / g2),
                    (d1 / g2).checked_mul(n2 / g1),
                ) {
                    return Ok(make_rat(arena, n, d));
                }
            }
            Ok(arena.push(Node::Div(sa, sb)))
        }
        Node::Pow(a, b) => {
            let (sa, sb) = (simplify_node(arena, a)?, simplify_node(arena, b)?);
            if is_zero(arena, sb) {
                return Ok(arena.push(Node::Int(1)));
            }
            if is_one(arena, sb) {
                return Ok(sa);
            }
            if is_one(arena, sa) {
                return Ok(arena.push(Node::Int(1)));
            }
            if let (Some((n, d)), Some((exp, 1))) = (as_rat(arena, sa), as_rat(arena, sb)) {
                let magnitude = exp.unsigned_abs();
                if magnitude <= 20 {
                    let e = magnitude as u32;
                    let (bn, bd) = if exp >= 0 { (n, d) } else { (d, n) };
                    if let (Some(rn), Some(rd)) = (bn.checked_pow(e), bd.checked_pow(e)) {
                        return Ok(make_rat(arena, rn, rd));
                    }
                }
            }
            Ok(arena.push(Node::Pow(sa, sb)))
        }
        Node::Call(FuncId::Deriv, args) if args.len() == 2 => {
            let (var_buf, var_len) = match arena.get(args[1]) {
                Some(Node::Var(buf, len)) => (*buf, *len as usize),
                _ => return Err(MathErr::Syntax),
            };
            let var_name = core::str::from_utf8(&var_buf[..var_len]).unwrap_or("x");
            let d = crate::diff::differentiate(arena, args[0], var_name)?;
            simplify_node(arena, d)
        }
        Node::Call(FuncId::Sqrt, args) if args.len() == 1 => {
            let sa = simplify_node(arena, args[0])?;
            if let Some(Node::Int(n)) = arena.get(sa).cloned() {
                if n >= 0 {
                    // Extraction des carrés parfaits : sqrt(12) -> 2*sqrt(3)
                    let (outside, inside) = extract_square_factor(n as u64);
                    if inside == 1 {
                        return Ok(arena.push(Node::Int(outside as i64)));
                    } else if outside > 1 {
                        let c_out = arena.push(Node::Int(outside as i64));
                        let c_in = arena.push(Node::Int(inside as i64));
                        let sq = arena.push(Node::Call(FuncId::Sqrt, alloc::vec![c_in]));
                        return Ok(arena.push(Node::Mul(c_out, sq)));
                    }
                }
            }
            Ok(arena.push(Node::Call(FuncId::Sqrt, alloc::vec![sa])))
        }
        Node::Call(f, args) => {
            let mut s_args = Vec::with_capacity(args.len());
            for arg in args {
                s_args.push(simplify_node(arena, arg)?);
            }
            Ok(arena.push(Node::Call(f, s_args)))
        }
        _ => Ok(id),
    }
}

fn extract_square_factor(mut n: u64) -> (u64, u64) {
    let mut out = 1u64;
    let mut d = 2u64;
    while d * d <= n && d <= 10_000 {
        while n % (d * d) == 0 {
            out *= d;
            n /= d * d;
        }
        d += if d == 2 { 1 } else { 2 };
    }
    (out, n)
}

fn as_rat(arena: &Arena, id: ExprId) -> Option<(i64, i64)> {
    match arena.get(id)? {
        Node::Int(n) => Some((*n, 1)),
        Node::Rational(n, d) => Some((*n, *d)),
        _ => None,
    }
}

fn is_zero(arena: &Arena, id: ExprId) -> bool {
    matches!(arena.get(id), Some(Node::Int(0) | Node::Rational(0, _)))
}

fn is_one(arena: &Arena, id: ExprId) -> bool {
    matches!(arena.get(id), Some(Node::Int(1)))
}

fn nodes_equal(arena: &Arena, a: ExprId, b: ExprId) -> bool {
    if a == b {
        return true;
    }
    match (arena.get(a), arena.get(b)) {
        (Some(Node::Int(x)), Some(Node::Int(y))) => x == y,
        (Some(Node::Rational(n1, d1)), Some(Node::Rational(n2, d2))) => n1 == n2 && d1 == d2,
        (Some(Node::ConstPi), Some(Node::ConstPi))
        | (Some(Node::ConstE), Some(Node::ConstE))
        | (Some(Node::ConstI), Some(Node::ConstI)) => true,
        (Some(Node::Var(b1, l1)), Some(Node::Var(b2, l2))) => {
            l1 == l2 && b1[..*l1 as usize] == b2[..*l2 as usize]
        }
        (Some(Node::Neg(x)), Some(Node::Neg(y))) => nodes_equal(arena, *x, *y),
        (Some(Node::Add(a1, b1)), Some(Node::Add(a2, b2)))
        | (Some(Node::Sub(a1, b1)), Some(Node::Sub(a2, b2)))
        | (Some(Node::Mul(a1, b1)), Some(Node::Mul(a2, b2)))
        | (Some(Node::Div(a1, b1)), Some(Node::Div(a2, b2)))
        | (Some(Node::Pow(a1, b1)), Some(Node::Pow(a2, b2))) => {
            nodes_equal(arena, *a1, *a2) && nodes_equal(arena, *b1, *b2)
        }
        _ => false,
    }
}
