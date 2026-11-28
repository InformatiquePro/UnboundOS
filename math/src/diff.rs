// SPDX-License-Identifier: GPL-3.0-only
extern crate alloc;
use crate::abi::{ExprId, MathErr};
use crate::arena::{Arena, FuncId, Node};

pub fn differentiate(arena: &mut Arena, id: ExprId, var: &str) -> Result<ExprId, MathErr> {
    let node = arena.get(id).cloned().ok_or(MathErr::Syntax)?;
    Ok(match node {
        Node::Int(_) | Node::Rational(_, _) | Node::Float(_) | Node::ConstPi | Node::ConstE | Node::ConstI => {
            arena.push(Node::Int(0))
        }
        Node::Var(buf, len) => {
            let name = core::str::from_utf8(&buf[..len as usize]).unwrap_or("");
            arena.push(Node::Int(if name == var { 1 } else { 0 }))
        }
        Node::Neg(a) => {
            let da = differentiate(arena, a, var)?;
            arena.push(Node::Neg(da))
        }
        Node::Add(a, b) => {
            let (da, db) = (differentiate(arena, a, var)?, differentiate(arena, b, var)?);
            arena.push(Node::Add(da, db))
        }
        Node::Sub(a, b) => {
            let (da, db) = (differentiate(arena, a, var)?, differentiate(arena, b, var)?);
            arena.push(Node::Sub(da, db))
        }
        Node::Mul(a, b) => {
            let (da, db) = (differentiate(arena, a, var)?, differentiate(arena, b, var)?);
            let l = arena.push(Node::Mul(da, b));
            let r = arena.push(Node::Mul(a, db));
            arena.push(Node::Add(l, r))
        }
        Node::Div(u, v) => {
            let (du, dv) = (differentiate(arena, u, var)?, differentiate(arena, v, var)?);
            let l = arena.push(Node::Mul(du, v));
            let r = arena.push(Node::Mul(u, dv));
            let num = arena.push(Node::Sub(l, r));
            let two = arena.push(Node::Int(2));
            let den = arena.push(Node::Pow(v, two));
            arena.push(Node::Div(num, den))
        }
        Node::Pow(u, v) => {
            if let Some(Node::Int(n)) = arena.get(v).cloned() {
                let du = differentiate(arena, u, var)?;
                let c_n = arena.push(Node::Int(n));
                let c_nm1 = arena.push(Node::Int(n - 1));
                let p = arena.push(Node::Pow(u, c_nm1));
                let m = arena.push(Node::Mul(c_n, p));
                arena.push(Node::Mul(m, du))
            } else {
                let (du, dv) = (differentiate(arena, u, var)?, differentiate(arena, v, var)?);
                let ln_u = arena.push(Node::Call(FuncId::Ln, alloc::vec![u]));
                let t1 = arena.push(Node::Mul(dv, ln_u));
                let du_u = arena.push(Node::Div(du, u));
                let t2 = arena.push(Node::Mul(v, du_u));
                let sum = arena.push(Node::Add(t1, t2));
                arena.push(Node::Mul(id, sum))
            }
        }
        Node::Call(FuncId::Sin, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            let c = arena.push(Node::Call(FuncId::Cos, alloc::vec![args[0]]));
            arena.push(Node::Mul(c, du))
        }
        Node::Call(FuncId::Cos, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            let s = arena.push(Node::Call(FuncId::Sin, alloc::vec![args[0]]));
            let ns = arena.push(Node::Neg(s));
            arena.push(Node::Mul(ns, du))
        }
        Node::Call(FuncId::Tan, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            let c = arena.push(Node::Call(FuncId::Cos, alloc::vec![args[0]]));
            let two = arena.push(Node::Int(2));
            let c2 = arena.push(Node::Pow(c, two));
            arena.push(Node::Div(du, c2))
        }
        Node::Call(FuncId::Exp, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            arena.push(Node::Mul(id, du))
        }
        Node::Call(FuncId::Ln, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            arena.push(Node::Div(du, args[0]))
        }
        Node::Call(FuncId::Sqrt, args) if args.len() == 1 => {
            let du = differentiate(arena, args[0], var)?;
            let two = arena.push(Node::Int(2));
            let den = arena.push(Node::Mul(two, id));
            arena.push(Node::Div(du, den))
        }
        _ => return Err(MathErr::Syntax),
    })
}
