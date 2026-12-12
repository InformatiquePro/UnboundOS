// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::ToString;
use graphite_ui::Ui;
use librecalc_abi::Key;

use crate::{
    constants::MAX_SEQUENCES,
    editor,
    model::{Modal, State, Tab},
    table, trace, window,
};

fn set_tab(state: &mut State, tab: Tab) {
    let changed = state.tab != tab;
    state.tab = tab;
    if tab != Tab::Graph {
        state.trace = false;
    }
    if changed && tab == Tab::Graph && state.graph_auto {
        window::auto_bounds(state);
    }
}

pub(crate) fn handle(ui: &mut Ui, state: &mut State) {
    if !matches!(state.modal, Modal::None) {
        return;
    }
    if state.editing {
        editor::handle(ui, state);
        return;
    }
    if state.tab == Tab::Graph && state.trace {
        trace::handle(ui, state);
        return;
    }
    if ui.take(Key::Back) {
        if state.tab == Tab::Expressions {
            ui.exit(0);
        } else {
            set_tab(state, Tab::Expressions);
        }
        return;
    }

    let shift = ui.held(Key::ShiftOn);
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);

    if state.tab == Tab::Table {
        handle_table(ui, state, shift, left, right, up, down);
        return;
    }
    if state.tab == Tab::Graph && shift {
        pan_graph(state, left, right, up, down);
    } else {
        change_tab(state, left, right);
        if state.tab == Tab::Expressions {
            move_expression_selection(state, up, down);
        }
    }

    match state.tab {
        Tab::Graph => handle_graph(ui, state, shift, down),
        Tab::Expressions => handle_expressions(ui, state),
        Tab::Table => {}
    }
}

fn handle_table(
    ui: &mut Ui,
    state: &mut State,
    shift: bool,
    left: bool,
    right: bool,
    up: bool,
    down: bool,
) {
    if shift {
        if left {
            set_tab(state, Tab::Graph);
        }
        if right {
            set_tab(state, Tab::Expressions);
        }
        return;
    }
    let last_row = table::row_count(state.table_start, state.table_end) - 1;
    if up {
        state.table_row = state.table_row.saturating_sub(1);
    }
    if down {
        state.table_row = (state.table_row + 1).min(last_row);
    }
    if left {
        state.table_column = state.table_column.saturating_sub(1);
    }
    if right {
        state.table_column = (state.table_column + 1).min(state.sequences.len());
    }
    table::ensure_cursor_visible(state);
    if ui.take(Key::OK) || ui.take(Key::EXE) {
        state.modal = Modal::TableSettings {
            field: 0,
            start: state.table_start.to_string(),
            end: state.table_end.to_string(),
        };
    }
}

fn pan_graph(state: &mut State, left: bool, right: bool, up: bool, down: bool) {
    let moved = left || right || up || down;
    let dx = (state.xmax - state.xmin) * 0.08;
    let dy = (state.ymax - state.ymin) * 0.08;
    if moved {
        state.graph_auto = false;
    }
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
        let tab = match state.tab {
            Tab::Expressions => Tab::Table,
            Tab::Graph => Tab::Expressions,
            Tab::Table => Tab::Graph,
        };
        set_tab(state, tab);
    }
    if right {
        let tab = match state.tab {
            Tab::Expressions => Tab::Graph,
            Tab::Graph => Tab::Table,
            Tab::Table => Tab::Expressions,
        };
        set_tab(state, tab);
    }
}

fn move_expression_selection(state: &mut State, up: bool, down: bool) {
    let max = if state.sequences.len() < MAX_SEQUENCES {
        state.sequences.len()
    } else {
        state.sequences.len().saturating_sub(1)
    };
    state.selected = state.selected.min(max);
    if up {
        state.selected = state.selected.saturating_sub(1);
    }
    if down {
        state.selected = (state.selected + 1).min(max);
    }
}

fn handle_graph(ui: &mut Ui, state: &mut State, shift: bool, down: bool) {
    if !shift && down {
        trace::enter(state);
        if state.trace {
            return;
        }
    }
    if ui.take(Key::Plus) {
        state.graph_auto = false;
        window::zoom(state, 0.75);
    }
    if ui.take(Key::Minus) {
        state.graph_auto = false;
        window::zoom(state, 1.0 / 0.75);
    }
    if ui.take(Key::OK) || ui.take(Key::EXE) {
        window::reset(state);
    }
}

fn handle_expressions(ui: &mut Ui, state: &mut State) {
    if ui.take(Key::Toolbox) && state.sequences.len() < MAX_SEQUENCES {
        state.modal = Modal::AddKind(0);
        return;
    }
    if state.selected >= state.sequences.len() {
        if (ui.take(Key::OK) || ui.take(Key::EXE)) && state.sequences.len() < MAX_SEQUENCES {
            state.modal = Modal::AddKind(0);
        }
        return;
    }
    if ui.take(Key::Backspace) {
        state.modal = Modal::ConfirmDelete {
            sequence: state.selected,
            selected: 0,
        };
        return;
    }
    if ui.take(Key::OK) {
        state.editing = true;
        state.cursor = state.sequences[state.selected].text.len();
    } else if ui.take(Key::EXE) {
        state.modal = Modal::Options {
            sequence: state.selected,
            row: 0,
        };
    }
}
