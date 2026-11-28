// SPDX-License-Identifier: GPL-3.0-only
use crate::abi::{CompiledFn, ExprId, MathErr};
use crate::arena::{Arena, Node};

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    PushF64 = 1, // Suivi d'un u64 f64::to_bits() dans ops[pc + 1]
    PushVar = 2, // op_data = 0..25 (A..Z), 26 (x), 27 (y), 28 (n), 29 (Ans), 30 (u_prev), 31 (u_prev2)
    Add = 10,
    Sub = 11,
    Mul = 12,
    Div = 13,
    Pow = 14,
    Neg = 15,
    Fact = 16,
    Call1 = 20, // op_data = FuncId as u8
    Call2 = 21, // op_data = FuncId as u8
}

#[inline]
pub fn encode_op(op: OpCode, data: u8) -> u64 {
    ((op as u64) << 56) | (data as u64)
}

#[inline]
pub fn decode_op(raw: u64) -> (u8, u8) {
    ((raw >> 56) as u8, (raw & 0xFF) as u8)
}

pub fn compile_expr(arena: &Arena, id: ExprId, out: &mut CompiledFn) -> Result<(), MathErr> {
    out.len = 0;
    emit_node(arena, id, out)
}

fn push_u64(out: &mut CompiledFn, word: u64) -> Result<(), MathErr> {
    if (out.len as usize) >= out.ops.len() {
        return Err(MathErr::OutOfMemory);
    }
    out.ops[out.len as usize] = word;
    out.len += 1;
    Ok(())
}

fn push_f64(out: &mut CompiledFn, val: f64) -> Result<(), MathErr> {
    push_u64(out, encode_op(OpCode::PushF64, 0))?;
    push_u64(out, val.to_bits())
}

fn emit_node(arena: &Arena, id: ExprId, out: &mut CompiledFn) -> Result<(), MathErr> {
    let node = arena.get(id).ok_or(MathErr::Syntax)?;
    match node {
        Node::Int(n) => push_f64(out, *n as f64),
        Node::Rational(n, d) => push_f64(out, (*n as f64) / (*d as f64)),
        Node::Float(x) => push_f64(out, *x),
        Node::ConstPi => push_f64(out, core::f64::consts::PI),
        Node::ConstE => push_f64(out, core::f64::consts::E),
        Node::ConstI => Err(MathErr::DomainError),
        Node::Var(buf, len) => {
            let name = core::str::from_utf8(&buf[..*len as usize]).unwrap_or("");
            let slot = match name {
                "x" => 26,
                "y" => 27,
                "n" => 28,
                "Ans" => 29,
                "u_n" | "u" => 30,
                "u_nm1" | "v" => 31,
                _ if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() => {
                    name.as_bytes()[0] - b'A'
                }
                _ => return Err(MathErr::UndefinedSymbol),
            };
            push_u64(out, encode_op(OpCode::PushVar, slot))
        }
        Node::Neg(a) => {
            emit_node(arena, *a, out)?;
            push_u64(out, encode_op(OpCode::Neg, 0))
        }
        Node::Fact(a) => {
            emit_node(arena, *a, out)?;
            push_u64(out, encode_op(OpCode::Fact, 0))
        }
        Node::Add(a, b) => {
            emit_node(arena, *a, out)?;
            emit_node(arena, *b, out)?;
            push_u64(out, encode_op(OpCode::Add, 0))
        }
        Node::Sub(a, b) => {
            emit_node(arena, *a, out)?;
            emit_node(arena, *b, out)?;
            push_u64(out, encode_op(OpCode::Sub, 0))
        }
        Node::Mul(a, b) => {
            emit_node(arena, *a, out)?;
            emit_node(arena, *b, out)?;
            push_u64(out, encode_op(OpCode::Mul, 0))
        }
        Node::Div(a, b) => {
            emit_node(arena, *a, out)?;
            emit_node(arena, *b, out)?;
            push_u64(out, encode_op(OpCode::Div, 0))
        }
        Node::Pow(a, b) => {
            emit_node(arena, *a, out)?;
            emit_node(arena, *b, out)?;
            push_u64(out, encode_op(OpCode::Pow, 0))
        }
        Node::Call(f, args) => {
            for arg in args {
                emit_node(arena, *arg, out)?;
            }
            match args.len() {
                1 => push_u64(out, encode_op(OpCode::Call1, *f as u8)),
                2 => push_u64(out, encode_op(OpCode::Call2, *f as u8)),
                _ => Err(MathErr::InvalidArgCount),
            }
        }
    }
}
