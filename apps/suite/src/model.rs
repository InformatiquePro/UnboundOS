// SPDX-License-Identifier: GPL-3.0-only

use alloc::{boxed::Box, format, string::String, vec::Vec};
use librecalc_math::{Arena, CompiledFn, MathContext, Scalar};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SequenceKind {
    Explicit,
    Recursive1,
    Recursive2,
}

impl SequenceKind {
    pub(crate) fn equation(self, name: &str, expression: &str) -> String {
        match self {
            Self::Explicit => format!("{name}n = {expression}"),
            Self::Recursive1 | Self::Recursive2 => format!("{name}n+1 = {expression}"),
        }
    }

    pub(crate) fn is_recursive(self) -> bool {
        self != Self::Explicit
    }
}

pub(crate) struct Sequence {
    pub(crate) kind: SequenceKind,
    pub(crate) text: String,
    pub(crate) initial: [f64; 2],
    pub(crate) compiled: Option<CompiledFn>,
    pub(crate) valid: bool,
    pub(crate) visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    Expressions,
    Graph,
    Table,
}

pub(crate) enum Modal {
    None,
    AddKind(usize),
    ConfirmDelete {
        sequence: usize,
        selected: usize,
    },
    Options {
        sequence: usize,
        row: usize,
    },
    Initials {
        sequence: usize,
        field: usize,
        values: [f64; 2],
        buffer: String,
    },
    TableSettings {
        field: usize,
        start: String,
        end: String,
    },
}

pub(crate) struct State {
    pub(crate) tab: Tab,
    pub(crate) selected: usize,
    pub(crate) sequences: Vec<Sequence>,
    pub(crate) editing: bool,
    pub(crate) cursor: usize,
    pub(crate) dirty: bool,
    pub(crate) modal: Modal,
    pub(crate) table_start: i32,
    pub(crate) table_end: i32,
    pub(crate) table_offset: i32,
    pub(crate) table_row: i32,
    pub(crate) table_column: usize,
    pub(crate) xmin: f64,
    pub(crate) xmax: f64,
    pub(crate) ymin: f64,
    pub(crate) ymax: f64,
    pub(crate) graph_auto: bool,
    pub(crate) trace: bool,
    pub(crate) trace_n: i32,
    pub(crate) trace_sequence: usize,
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
            sequences: Vec::new(),
            editing: false,
            cursor: 0,
            dirty: false,
            modal: Modal::None,
            table_start: 0,
            table_end: 20,
            table_offset: 0,
            table_row: 0,
            table_column: 0,
            xmin: 0.0,
            xmax: 20.0,
            ymin: -5.0,
            ymax: 5.0,
            graph_auto: true,
            trace: false,
            trace_n: 0,
            trace_sequence: 0,
            ctx,
            _arena: arena,
        })
    }
}
