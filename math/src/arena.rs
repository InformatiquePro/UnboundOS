// SPDX-License-Identifier: GPL-3.0-only
extern crate alloc;
use alloc::vec::Vec;
use core::fmt::Write;
use crate::abi::{ExprId, MathErr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FuncId {
    Sin, Cos, Tan, Asin, Acos, Atan,
    Sinh, Cosh, Tanh,
    Ln, Log10, LogBase, Exp, Sqrt, RootN, Abs, Sign,
    Floor, Ceil, Round, Frac,
    Re, Im, Arg, Conj,
    Gcd, Lcm, Comb, Perm,
    Deriv, Integral, Sum, Prod,
    Simplify, Expand, Factor, Solve, Taylor,
}

impl FuncId {
    pub fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "sin" => Self::Sin,
            "cos" => Self::Cos,
            "tan" => Self::Tan,
            "asin" | "arcsin" => Self::Asin,
            "acos" | "arccos" => Self::Acos,
            "atan" | "arctan" => Self::Atan,
            "sinh" => Self::Sinh,
            "cosh" => Self::Cosh,
            "tanh" => Self::Tanh,
            "ln" => Self::Ln,
            "log" | "log10" => Self::Log10,
            "logb" => Self::LogBase,
            "exp" => Self::Exp,
            "sqrt" => Self::Sqrt,
            "root" => Self::RootN,
            "abs" => Self::Abs,
            "sign" => Self::Sign,
            "floor" => Self::Floor,
            "ceil" => Self::Ceil,
            "round" => Self::Round,
            "frac" => Self::Frac,
            "re" | "Re" => Self::Re,
            "im" | "Im" => Self::Im,
            "arg" => Self::Arg,
            "conj" => Self::Conj,
            "gcd" | "pgcd" => Self::Gcd,
            "lcm" | "ppcm" => Self::Lcm,
            "comb" | "nCr" => Self::Comb,
            "perm" | "nPr" => Self::Perm,
            "deriv" | "diff" => Self::Deriv,
            "int" | "integrate" => Self::Integral,
            "sum" => Self::Sum,
            "prod" => Self::Prod,
            "simplify" => Self::Simplify,
            "expand" => Self::Expand,
            "factor" => Self::Factor,
            "solve" => Self::Solve,
            "taylor" => Self::Taylor,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Sin => "sin",
            Self::Cos => "cos",
            Self::Tan => "tan",
            Self::Asin => "asin",
            Self::Acos => "acos",
            Self::Atan => "atan",
            Self::Sinh => "sinh",
            Self::Cosh => "cosh",
            Self::Tanh => "tanh",
            Self::Ln => "ln",
            Self::Log10 => "log",
            Self::LogBase => "logb",
            Self::Exp => "exp",
            Self::Sqrt => "√",
            Self::RootN => "root",
            Self::Abs => "abs",
            Self::Sign => "sign",
            Self::Floor => "floor",
            Self::Ceil => "ceil",
            Self::Round => "round",
            Self::Frac => "frac",
            Self::Re => "Re",
            Self::Im => "Im",
            Self::Arg => "arg",
            Self::Conj => "conj",
            Self::Gcd => "gcd",
            Self::Lcm => "lcm",
            Self::Comb => "comb",
            Self::Perm => "perm",
            Self::Deriv => "deriv",
            Self::Integral => "int",
            Self::Sum => "sum",
            Self::Prod => "prod",
            Self::Simplify => "simplify",
            Self::Expand => "expand",
            Self::Factor => "factor",
            Self::Solve => "solve",
            Self::Taylor => "taylor",
        }
    }
}

#[derive(Clone, Debug)]
pub enum Node {
    Int(i64),
    Rational(i64, i64),
    Float(f64),
    ConstPi,
    ConstE,
    ConstI,
    Var([u8; 8], u8),
    Neg(ExprId),
    Add(ExprId, ExprId),
    Sub(ExprId, ExprId),
    Mul(ExprId, ExprId),
    Div(ExprId, ExprId),
    Pow(ExprId, ExprId),
    Fact(ExprId),
    Call(FuncId, Vec<ExprId>),
}

pub struct Arena {
    pub nodes: Vec<Node>,
}

impl Arena {
    pub const fn new() -> Self {
        Self { nodes: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    pub fn push(&mut self, node: Node) -> ExprId {
        let id = self.nodes.len() as ExprId;
        self.nodes.push(node);
        id
    }

    pub fn get(&self, id: ExprId) -> Option<&Node> {
        self.nodes.get(id as usize)
    }

    pub fn var_node(&mut self, name: &str) -> Result<ExprId, MathErr> {
        let bytes = name.as_bytes();
        if bytes.is_empty() || bytes.len() > 8 {
            return Err(MathErr::Syntax);
        }
        let mut buf = [0u8; 8];
        buf[..bytes.len()].copy_from_slice(bytes);
        Ok(self.push(Node::Var(buf, bytes.len() as u8)))
    }

    pub fn format(&self, id: ExprId, out: &mut dyn Write) -> core::fmt::Result {
        let Some(node) = self.get(id) else {
            return write!(out, "?");
        };
        match node {
            Node::Int(n) => write!(out, "{}", n),
            Node::Rational(n, 1) => write!(out, "{}", n),
            Node::Rational(n, d) => write!(out, "{}/{}", n, d),
            Node::Float(x) => write!(out, "{}", x),
            Node::ConstPi => write!(out, "π"),
            Node::ConstE => write!(out, "e"),
            Node::ConstI => write!(out, "i"),
            Node::Var(buf, len) => {
                let s = core::str::from_utf8(&buf[..*len as usize]).unwrap_or("?");
                write!(out, "{}", s)
            }
            Node::Neg(a) => {
                write!(out, "-")?;
                self.format_parens(*a, 3, out)
            }
            Node::Add(a, b) => {
                self.format(*a, out)?;
                write!(out, "+")?;
                self.format(*b, out)
            }
            Node::Sub(a, b) => {
                self.format(*a, out)?;
                write!(out, "-")?;
                self.format_parens(*b, 1, out)
            }
            Node::Mul(a, b) => {
                self.format_parens(*a, 2, out)?;
                write!(out, "*")?;
                self.format_parens(*b, 2, out)
            }
            Node::Div(a, b) => {
                self.format_parens(*a, 2, out)?;
                write!(out, "/")?;
                self.format_parens(*b, 3, out)
            }
            Node::Pow(a, b) => {
                self.format_parens(*a, 4, out)?;
                write!(out, "^")?;
                self.format_parens(*b, 4, out)
            }
            Node::Fact(a) => {
                self.format_parens(*a, 4, out)?;
                write!(out, "!")
            }
            Node::Call(func, args) => {
                write!(out, "{}(", func.name())?;
                for (i, arg) in args.iter().enumerate() {
                    if i > 0 {
                        write!(out, ",")?;
                    }
                    self.format(*arg, out)?;
                }
                write!(out, ")")
            }
        }
    }

    fn format_parens(&self, id: ExprId, parent_prec: u8, out: &mut dyn Write) -> core::fmt::Result {
        let need_parens = match self.get(id) {
            Some(Node::Add(_, _) | Node::Sub(_, _)) => parent_prec >= 1,
            Some(Node::Mul(_, _) | Node::Div(_, _)) => parent_prec >= 3,
            Some(Node::Neg(_)) => parent_prec >= 3,
            Some(Node::Pow(_, _)) => parent_prec >= 4,
            _ => false,
        };
        if need_parens {
            write!(out, "(")?;
            self.format(id, out)?;
            write!(out, ")")
        } else {
            self.format(id, out)
        }
    }
}
