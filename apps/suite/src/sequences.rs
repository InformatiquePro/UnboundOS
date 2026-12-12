// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    constants::MAX_SEQUENCES,
    model::{Sequence, SequenceKind, State},
    sequence_names::{default_expression, rename_expression},
};

pub(crate) fn add(state: &mut State, kind: SequenceKind) {
    if state.sequences.len() >= MAX_SEQUENCES {
        return;
    }
    let index = state.sequences.len();
    state.sequences.push(Sequence {
        kind,
        text: default_expression(index, kind),
        initial: [1.0, 1.0],
        compiled: None,
        valid: false,
        visible: true,
    });
    state.selected = index;
    state.editing = true;
    state.cursor = state.sequences[index].text.len();
    state.dirty = true;
    state.graph_auto = true;
}

pub(crate) fn remove(state: &mut State, index: usize) {
    if index >= state.sequences.len() {
        return;
    }
    state.sequences.remove(index);
    for new_index in index..state.sequences.len() {
        let old_index = new_index + 1;
        state.sequences[new_index].text =
            rename_expression(&state.sequences[new_index].text, old_index, new_index);
    }
    if state.selected > index {
        state.selected -= 1;
    } else {
        state.selected = state.selected.min(state.sequences.len());
    }
    state.table_column = state.table_column.min(state.sequences.len());
    state.trace = false;
    state.dirty = true;
    state.graph_auto = true;
}
