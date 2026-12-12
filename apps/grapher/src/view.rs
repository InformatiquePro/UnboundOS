// SPDX-License-Identifier: GPL-3.0-only

use alloc::format;
use graphite_ui::{Align, Font, Ui, color::AMBER_600};

use crate::{
    constants::{COLORS, MAX_FUNCS, NAMES},
    model::{State, Tab},
    strings,
};

pub(crate) fn has_expression(state: &State) -> bool {
    state
        .functions
        .iter()
        .any(|function| !function.text.trim().is_empty())
}

pub(crate) fn draw_tabs(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    let theme = ui.theme;
    let tabs = [
        (Tab::Expressions, strings.expressions),
        (Tab::Graph, strings.graph),
        (Tab::Table, strings.table),
    ];
    ui.row()
        .padding(10, 4)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            for (tab, label) in tabs {
                let active = state.tab == tab;
                ui.row()
                    .background(if active { theme.accent } else { theme.surface })
                    .radius(8)
                    .padding(10, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(label).font(Font::SmallStrong).color(if active {
                            theme.background
                        } else {
                            theme.secondary
                        });
                    });
            }
        });
}

pub(crate) fn draw_empty(ui: &mut Ui, strings: &strings::Strings) {
    let theme = ui.theme;
    ui.column()
        .grow(1)
        .padding(16, 16)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            ui.spacer();
            ui.text(strings.no_function)
                .font(Font::BodyStrong)
                .color(theme.secondary);
            ui.text(strings.add_equation)
                .font(Font::Small)
                .color(theme.secondary);
            ui.spacer();
        });
}

pub(crate) fn draw_expressions(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    let theme = ui.theme;
    ui.column().grow(1).padding(10, 6).gap(4).show(|ui| {
        for (index, function) in state.functions.iter().enumerate() {
            let selected = index == state.selected;
            let color = if function.valid || function.text.trim().is_empty() {
                COLORS[index]
            } else {
                AMBER_600
            };
            let mut text = function.text.clone();
            if selected && state.editing {
                let cursor = state.cursor.min(text.len());
                if text.is_char_boundary(cursor) {
                    text.insert(cursor, '|');
                }
            }
            ui.row()
                .background(if selected { theme.track } else { theme.surface })
                .radius(8)
                .padding(8, 6)
                .gap(6)
                .align(Align::Center)
                .show(|ui| {
                    ui.column()
                        .width(10)
                        .height(10)
                        .radius(5)
                        .background(color)
                        .show(|_| {});
                    ui.text(&format!("{}(x) =", NAMES[index]))
                        .font(Font::SmallStrong)
                        .color(if function.visible {
                            color
                        } else {
                            theme.secondary
                        });
                    ui.text(&text)
                        .font(Font::BodyStrong)
                        .color(if function.visible {
                            theme.text
                        } else {
                            theme.secondary
                        });
                    ui.spacer();
                    ui.row()
                        .background(if selected { theme.surface } else { theme.track })
                        .radius(4)
                        .padding(4, 1)
                        .show(|ui| {
                            ui.text("...")
                                .font(Font::SmallStrong)
                                .color(theme.secondary);
                        });
                });
            if selected && function.valid {
                ui.row().padding(24, 0).show(|ui| {
                    ui.text(function.kind.label(strings))
                        .font(Font::Small)
                        .color(theme.secondary);
                });
            }
        }
        if state.functions.len() < MAX_FUNCS {
            let selected = state.selected >= state.functions.len();
            ui.row()
                .background(if selected { theme.track } else { theme.surface })
                .radius(8)
                .padding(8, 6)
                .gap(8)
                .align(Align::Center)
                .show(|ui| {
                    ui.text("+").font(Font::TitleStrong).color(if selected {
                        theme.accent
                    } else {
                        theme.secondary
                    });
                    ui.text(strings.add_equation)
                        .font(Font::BodyStrong)
                        .color(if selected { theme.accent } else { theme.text });
                });
        }
        ui.text(strings.empty)
            .font(Font::Small)
            .color(theme.secondary);
    });
}
