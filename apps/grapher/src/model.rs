// SPDX-License-Identifier: GPL-3.0-only

use alloc::{boxed::Box, string::String, vec::Vec};
use librecalc_math::{Arena, CompiledFn, MathContext, Scalar};

use crate::strings;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Expressions,
    Graph,
    Table,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum FunctionKind {
    Constant,
    Linear,
    Affine,
    Quadratic,
    Cubic,
    Polynomial,
    Rational,
    Inverse,
    Trig,
    Exponential,
    Logarithm,
    Sqrt,
    Abs,
    Other,
}

impl FunctionKind {
    pub(crate) fn label(self, strings: &strings::Strings) -> &'static str {
        match self {
            Self::Constant => strings.type_constant,
            Self::Linear => strings.type_linear,
            Self::Affine => strings.type_affine,
            Self::Quadratic => strings.type_quadratic,
            Self::Cubic => strings.type_cubic,
            Self::Polynomial => strings.type_polynomial,
            Self::Rational => strings.type_rational,
            Self::Inverse => strings.type_inverse,
            Self::Trig => strings.type_trig,
            Self::Exponential => strings.type_exponential,
            Self::Logarithm => strings.type_logarithm,
            Self::Sqrt => strings.type_sqrt,
            Self::Abs => strings.type_abs,
            Self::Other => strings.type_function,
        }
    }
}

pub(crate) enum Modal {
    None,
    Templates(usize),
    TableSettings(usize, String),
    FunctionOptions {
        function: usize,
        row: usize,
        buffer: String,
    },
}

pub(crate) struct Function {
    pub(crate) text: String,
    pub(crate) compiled: Option<CompiledFn>,
    pub(crate) valid: bool,
    pub(crate) kind: FunctionKind,
    pub(crate) visible: bool,
    /// `None` represents the automatic domain ]-infinity; +infinity[.
    pub(crate) domain: Option<(f64, f64)>,
}

impl Function {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            text: String::from(text),
            compiled: None,
            valid: false,
            kind: FunctionKind::Other,
            visible: true,
            domain: None,
        }
    }
}

pub(crate) struct State {
    pub(crate) tab: Tab,
    pub(crate) selected: usize,
    pub(crate) functions: Vec<Function>,
    pub(crate) dirty: bool,
    pub(crate) xmin: f64,
    pub(crate) xmax: f64,
    pub(crate) ymin: f64,
    pub(crate) ymax: f64,
    pub(crate) table_start: f64,
    pub(crate) table_end: f64,
    pub(crate) table_step: f64,
    pub(crate) table_offset: usize,
    pub(crate) modal: Modal,
    pub(crate) editing: bool,
    pub(crate) cursor: usize,
    pub(crate) trace: bool,
    pub(crate) trace_follow: bool,
    pub(crate) trace_function: usize,
    pub(crate) trace_x: f64,
    pub(crate) trace_y: f64,
    pub(crate) ctx: MathContext,
    pub(crate) _arena: Box<Arena>,
}

impl State {
    pub(crate) fn new() -> Box<Self> {
        let mut arena = Box::new(Arena::new());
        let arena_ptr: *mut Arena = &mut *arena;
        let ctx = MathContext {
            arena_ptr,
            vars: [Scalar::Rational(0, 1); 26],
            ans: Scalar::Rational(0, 1),
            cas_hook: None,
        };
        Box::new(Self {
            tab: Tab::Expressions,
            selected: 0,
            functions: Vec::new(),
            dirty: true,
            xmin: -5.0,
            xmax: 5.0,
            ymin: -2.5,
            ymax: 2.5,
            table_start: -5.0,
            table_end: 5.0,
            table_step: 1.0,
            table_offset: 0,
            modal: Modal::None,
            editing: false,
            cursor: 0,
            trace: false,
            trace_follow: false,
            trace_function: 0,
            trace_x: 0.0,
            trace_y: 0.0,
            ctx,
            _arena: arena,
        })
    }
}
