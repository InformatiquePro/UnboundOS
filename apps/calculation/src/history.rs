// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use librecalc_math::Scalar;

pub struct Calculation {
    pub expression: String,
    pub simplified: String,
    pub exact: String,
    pub decimal: String,
    pub is_error: bool,
    pub scalar: Scalar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HistoryPart {
    Expression,
    Result,
    More,
}

impl HistoryPart {
    pub fn previous(self) -> Self {
        match self {
            Self::Expression => Self::Expression,
            Self::Result => Self::Expression,
            Self::More => Self::Result,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Expression => Self::Result,
            Self::Result | Self::More => Self::More,
        }
    }
}

#[derive(Clone, Copy)]
pub struct HistorySelection {
    pub row: usize,
    pub part: HistoryPart,
}

impl HistorySelection {
    pub fn expression(row: usize) -> Self {
        Self {
            row,
            part: HistoryPart::Expression,
        }
    }
}
