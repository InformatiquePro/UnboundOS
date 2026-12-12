// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;

use crate::{
    compiler,
    drawing::angle_mode,
    graph_view, input, modals,
    model::{State, Tab},
    strings, table_view, view,
};

pub(crate) fn main() -> u32 {
    let mut state = State::new();
    compiler::recompile(&mut state);
    graphite_ui::run(|ui| render(ui, &mut state))
}

fn render(ui: &mut Ui, state: &mut State) {
    let angle = angle_mode();
    input::handle(ui, state, angle);
    if state.dirty {
        compiler::recompile(state);
    }
    let strings = strings::get();
    ui.status_bar(strings.app_name);
    view::draw_tabs(ui, state, strings);
    match state.tab {
        Tab::Expressions => view::draw_expressions(ui, state, strings),
        Tab::Graph if view::has_expression(state) => graph_view::draw(ui, state, angle),
        Tab::Graph => view::draw_empty(ui, strings),
        Tab::Table => table_view::draw(ui, state, strings, angle),
    }
    draw_hints(ui, state, strings);
    modals::draw(ui, state, strings);
}

fn draw_hints(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    match state.tab {
        Tab::Expressions if state.editing => ui.hints(&[("OK", strings.validate)]),
        Tab::Expressions if state.selected < state.functions.len() => ui.hints(&[
            ("OK", strings.edit),
            ("EXE", strings.options),
            ("Back", strings.quit),
        ]),
        Tab::Expressions => ui.hints(&[("OK", strings.add), ("Back", strings.quit)]),
        Tab::Graph if state.trace => {
            let action = if state.trace_follow {
                strings.free
            } else {
                strings.follow
            };
            ui.hints(&[
                ("Arrows", strings.pan),
                ("OK", action),
                ("Back", strings.quit),
            ]);
        }
        Tab::Graph => ui.hints(&[
            ("+/-", strings.zoom),
            ("Down", strings.trace),
            ("Back", strings.quit),
        ]),
        Tab::Table => ui.hints(&[("OK", strings.table_settings), ("Back", strings.quit)]),
    }
}
