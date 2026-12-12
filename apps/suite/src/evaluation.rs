// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    constants::MAX_RECURSIVE_INDEX,
    model::{SequenceKind, State},
    sequence_math::{recursive_1, recursive_2},
};

pub(crate) fn value(state: &State, index: usize, n: i32) -> f64 {
    let Some(sequence) = state.sequences.get(index) else {
        return f64::NAN;
    };
    let Some(compiled) = sequence.compiled.as_ref() else {
        return f64::NAN;
    };
    match sequence.kind {
        SequenceKind::Explicit => librecalc_math::run_seq(&state.ctx, compiled, 0.0, 0.0, n),
        SequenceKind::Recursive1 if n <= MAX_RECURSIVE_INDEX => {
            recursive_1(sequence.initial[0], n, |current, equation_n| {
                librecalc_math::run_seq(&state.ctx, compiled, current, 0.0, equation_n)
            })
        }
        SequenceKind::Recursive2 if n <= MAX_RECURSIVE_INDEX => {
            recursive_2(sequence.initial, n, |current, previous, equation_n| {
                librecalc_math::run_seq(&state.ctx, compiled, current, previous, equation_n)
            })
        }
        SequenceKind::Recursive1 | SequenceKind::Recursive2 => f64::NAN,
    }
}

/// Visits a range in one pass so graph framing remains linear for recurrences.
pub(crate) fn visit<F>(state: &State, index: usize, start: i32, end: i32, mut visitor: F)
where
    F: FnMut(i32, f64),
{
    if start > end {
        return;
    }
    let Some(sequence) = state.sequences.get(index) else {
        return;
    };
    let Some(compiled) = sequence.compiled.as_ref() else {
        return;
    };
    match sequence.kind {
        SequenceKind::Explicit => {
            for n in start..=end {
                visitor(
                    n,
                    librecalc_math::run_seq(&state.ctx, compiled, 0.0, 0.0, n),
                );
            }
        }
        SequenceKind::Recursive1 => {
            let mut current = sequence.initial[0];
            if start <= 0 && end >= 0 {
                visitor(0, current);
            }
            for target in 1..=end.clamp(0, MAX_RECURSIVE_INDEX) {
                current = librecalc_math::run_seq(&state.ctx, compiled, current, 0.0, target - 1);
                if target >= start {
                    visitor(target, current);
                }
            }
        }
        SequenceKind::Recursive2 => {
            let (mut previous, mut current) = (sequence.initial[0], sequence.initial[1]);
            if start <= 0 && end >= 0 {
                visitor(0, previous);
            }
            if start <= 1 && end >= 1 {
                visitor(1, current);
            }
            for target in 2..=end.clamp(1, MAX_RECURSIVE_INDEX) {
                let next =
                    librecalc_math::run_seq(&state.ctx, compiled, current, previous, target - 1);
                previous = current;
                current = next;
                if target >= start {
                    visitor(target, current);
                }
            }
        }
    }
}
