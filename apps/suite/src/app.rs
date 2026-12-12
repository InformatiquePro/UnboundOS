// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;

use crate::{
    compiler, expressions_view, graph_view, input, modals,
    model::{State, Tab},
    strings, table_view, view,
};

pub(crate) fn main() -> u32 {
    let mut state = State::new();
    graphite_ui::run(|ui| render(ui, &mut state))
}

fn render(ui: &mut Ui, state: &mut State) {
    input::handle(ui, state);
    if state.dirty {
        compiler::recompile(state);
    }
    let strings = strings::get();
    ui.status_bar(strings.app_name);
    view::draw_tabs(ui, state, strings);
    match state.tab {
        Tab::Expressions => expressions_view::draw(ui, state, strings),
        Tab::Graph => graph_view::draw(ui, state, strings),
        Tab::Table => table_view::draw(ui, state, strings),
    }
    draw_hints(ui, state, strings);
    modals::draw(ui, state, strings);
}

fn draw_hints(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    match state.tab {
        Tab::Expressions if state.editing => ui.hints(&[("OK", strings.validate)]),
        Tab::Expressions if state.selected < state.sequences.len() => ui.hints(&[
            ("OK", strings.edit),
            ("EXE", strings.options),
            ("Del", strings.delete),
            ("Back", strings.quit),
        ]),
        Tab::Expressions => ui.hints(&[("OK", strings.add_sequence), ("Back", strings.quit)]),
        Tab::Graph if state.trace => {
            ui.hints(&[
                ("Arrows", strings.pan),
                ("OK", strings.back),
                ("Back", strings.back),
            ]);
        }
        Tab::Graph => ui.hints(&[
            ("Down", "Trace"),
            ("+/-", strings.zoom),
            ("Back", strings.back),
        ]),
        Tab::Table => ui.hints(&[
            ("Arrows", strings.pan),
            ("OK", strings.table_settings),
            ("Back", strings.back),
        ]),
    }
}
