// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::{Align, Font, Ui};

use crate::{
    model::{State, Tab},
    strings,
};

pub(crate) fn draw_tabs(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    let theme = ui.theme;
    let tabs = [
        (state.tab == Tab::Expressions, strings.expressions),
        (state.tab == Tab::Graph, strings.graph),
        (state.tab == Tab::Table, strings.table),
    ];
    ui.row()
        .padding(10, 4)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            for (active, label) in tabs {
                ui.row()
                    .background(if active { theme.accent } else { theme.surface })
                    .radius(8)
                    .padding(10, 4)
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
