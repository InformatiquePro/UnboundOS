// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use graphite_ui::Ui;
use librecalc_abi::Key;
use librecalc_math::AngleMode;

use crate::{
    constants::{MAX_FUNCS, TABLE_VISIBLE},
    editor,
    model::{Modal, State, Tab},
    numbers::{format_number, table_row_count},
    trace, window,
};

pub(crate) fn handle(ui: &mut Ui, state: &mut State, angle: AngleMode) {
    if !matches!(state.modal, Modal::None) {
        return;
    }
    if state.editing {
        editor::handle(ui, state);
        return;
    }
    if ui.take(Key::Back) {
        if state.trace {
            state.trace = false;
        } else {
            ui.exit(0);
        }
        return;
    }
    if state.tab == Tab::Graph && state.trace {
        trace::handle(ui, state, angle);
        return;
    }

    let shift = ui.held(Key::ShiftOn);
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);
    if state.tab == Tab::Graph && shift {
        pan_graph(state, left, right, up, down);
    } else {
        change_tab(state, left, right);
        move_selection(state, up, down);
    }

    match state.tab {
        Tab::Graph => handle_graph(ui, state, shift, down),
        Tab::Table => handle_table(ui, state),
        Tab::Expressions => handle_expressions(ui, state),
    }
}

fn pan_graph(state: &mut State, left: bool, right: bool, up: bool, down: bool) {
    let dx = (state.xmax - state.xmin) * 0.08;
    let dy = (state.ymax - state.ymin) * 0.08;
    if left {
        state.xmin -= dx;
        state.xmax -= dx;
    }
    if right {
        state.xmin += dx;
        state.xmax += dx;
    }
    if up {
        state.ymin += dy;
        state.ymax += dy;
    }
    if down {
        state.ymin -= dy;
        state.ymax -= dy;
    }
}

fn change_tab(state: &mut State, left: bool, right: bool) {
    if left {
        state.tab = match state.tab {
            Tab::Expressions => Tab::Table,
            Tab::Graph => Tab::Expressions,
            Tab::Table => Tab::Graph,
        };
    }
    if right {
        state.tab = match state.tab {
            Tab::Expressions => Tab::Graph,
            Tab::Graph => Tab::Table,
            Tab::Table => Tab::Expressions,
        };
    }
}

fn move_selection(state: &mut State, up: bool, down: bool) {
    match state.tab {
        Tab::Expressions => {
            let max = if state.functions.len() < MAX_FUNCS {
                state.functions.len()
            } else {
                state.functions.len().saturating_sub(1)
            };
            state.selected = state.selected.min(max);
            if up {
                state.selected = state.selected.saturating_sub(1);
            }
            if down && state.selected < max {
                state.selected += 1;
            }
        }
        Tab::Table => {
            let rows = table_row_count(state.table_start, state.table_end, state.table_step);
            let max = rows.saturating_sub(TABLE_VISIBLE);
            state.table_offset = state.table_offset.min(max);
            if up {
                state.table_offset = state.table_offset.saturating_sub(1);
            }
            if down {
                state.table_offset = (state.table_offset + 1).min(max);
            }
        }
        Tab::Graph => {}
    }
}

fn handle_graph(ui: &mut Ui, state: &mut State, shift: bool, down: bool) {
    if !shift && down {
        trace::enter(state);
        return;
    }
    if ui.take(Key::Plus) {
        window::zoom(state, 0.75);
    }
    if ui.take(Key::Minus) {
        window::zoom(state, 1.0 / 0.75);
    }
    if ui.take(Key::OK) || ui.take(Key::EXE) {
        window::reset(state);
    }
}

fn handle_table(ui: &mut Ui, state: &mut State) {
    if ui.take(Key::OK) || ui.take(Key::EXE) {
        state.modal = Modal::TableSettings(0, format_number(state.table_start));
    }
}

fn handle_expressions(ui: &mut Ui, state: &mut State) {
    let count = state.functions.len();
    if ui.take(Key::Toolbox) && count < MAX_FUNCS {
        state.modal = Modal::Templates(0);
        return;
    }
    if state.selected >= count {
        if (ui.take(Key::OK) || ui.take(Key::EXE)) && count < MAX_FUNCS {
            state.modal = Modal::Templates(0);
        }
        return;
    }
    if ui.take(Key::OK) {
        state.editing = true;
        state.cursor = state.functions[state.selected].text.len();
        return;
    }
    if ui.take(Key::EXE) {
        state.modal = Modal::FunctionOptions {
            function: state.selected,
            row: 0,
            buffer: String::new(),
        };
        return;
    }
    if ui.take(Key::Backspace) && state.functions[state.selected].text.is_empty() {
        state.functions.remove(state.selected);
        state.selected = state.selected.min(state.functions.len());
        state.dirty = true;
    }
}
