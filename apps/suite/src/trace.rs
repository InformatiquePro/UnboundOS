// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use librecalc_abi::Key;

use crate::{
    constants::MAX_RECURSIVE_INDEX,
    evaluation,
    model::{SequenceKind, State},
    table::last_n,
};

fn minimum_n(kind: SequenceKind) -> i32 {
    if kind == SequenceKind::Explicit {
        i32::MIN
    } else {
        0
    }
}

pub(crate) fn enter(state: &mut State) {
    let last = last_n(state);
    for n in state.table_start..=last {
        for (index, sequence) in state.sequences.iter().enumerate() {
            if sequence.visible && sequence.valid && evaluation::value(state, index, n).is_finite()
            {
                state.trace = true;
                state.trace_n = n;
                state.trace_sequence = index;
                return;
            }
        }
    }
}

fn switch_sequence(state: &mut State, direction: isize) {
    let count = state.sequences.len();
    if count == 0 {
        return;
    }
    for step in 1..=count {
        let candidate = if direction < 0 {
            (state.trace_sequence + count - step) % count
        } else {
            (state.trace_sequence + step) % count
        };
        let sequence = &state.sequences[candidate];
        if sequence.visible && sequence.valid {
            state.trace_sequence = candidate;
            state.trace_n = state.trace_n.max(minimum_n(sequence.kind));
            return;
        }
    }
}

pub(crate) fn handle(ui: &mut Ui, state: &mut State) {
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.trace = false;
        return;
    }
    if ui.take(Key::Left) {
        let minimum = state
            .sequences
            .get(state.trace_sequence)
            .map_or(i32::MIN, |sequence| minimum_n(sequence.kind));
        state.trace_n = state.trace_n.saturating_sub(1).max(minimum);
    }
    if ui.take(Key::Right) {
        let maximum = state
            .sequences
            .get(state.trace_sequence)
            .map_or(i32::MAX, |sequence| {
                if sequence.kind == SequenceKind::Explicit {
                    i32::MAX
                } else {
                    MAX_RECURSIVE_INDEX
                }
            });
        state.trace_n = state.trace_n.saturating_add(1).min(maximum);
    }
    if ui.take(Key::Up) {
        switch_sequence(state, -1);
    }
    if ui.take(Key::Down) {
        switch_sequence(state, 1);
    }
    follow(state);
}

pub(crate) fn follow(state: &mut State) {
    let n = f64::from(state.trace_n);
    let width = (state.xmax - state.xmin).max(1.0);
    if n < state.xmin {
        let shift = n - state.xmin - width * 0.1;
        state.xmin += shift;
        state.xmax += shift;
    } else if n > state.xmax {
        let shift = n - state.xmax + width * 0.1;
        state.xmin += shift;
        state.xmax += shift;
    }
    let value = evaluation::value(state, state.trace_sequence, state.trace_n);
    if !value.is_finite() || (state.ymin..=state.ymax).contains(&value) {
        return;
    }
    let height = (state.ymax - state.ymin).max(1.0);
    state.ymin = value - height / 2.0;
    state.ymax = value + height / 2.0;
}
