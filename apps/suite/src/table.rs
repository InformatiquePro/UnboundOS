// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    constants::{TABLE_MAX_ROWS, TABLE_VISIBLE},
    model::State,
};

pub(crate) fn row_count(start: i32, end: i32) -> i32 {
    let count = i64::from(end) - i64::from(start) + 1;
    count.clamp(1, i64::from(TABLE_MAX_ROWS)) as i32
}

pub(crate) fn n_at(start: i32, row: i32) -> i32 {
    start.saturating_add(row)
}

pub(crate) fn normalize(state: &mut State) {
    if state.table_end < state.table_start {
        core::mem::swap(&mut state.table_start, &mut state.table_end);
    }
    let rows = row_count(state.table_start, state.table_end);
    state.table_row = state.table_row.clamp(0, rows - 1);
    state.table_offset = state
        .table_offset
        .clamp(0, (rows - TABLE_VISIBLE as i32).max(0));
    ensure_cursor_visible(state);
}

pub(crate) fn ensure_cursor_visible(state: &mut State) {
    let visible = TABLE_VISIBLE as i32;
    if state.table_row < state.table_offset {
        state.table_offset = state.table_row;
    } else if state.table_row >= state.table_offset + visible {
        state.table_offset = state.table_row - visible + 1;
    }
    let rows = row_count(state.table_start, state.table_end);
    state.table_offset = state.table_offset.clamp(0, (rows - visible).max(0));
}

pub(crate) fn last_n(state: &State) -> i32 {
    n_at(
        state.table_start,
        row_count(state.table_start, state.table_end) - 1,
    )
}
