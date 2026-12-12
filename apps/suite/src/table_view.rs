// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::ToString;
use graphite_ui::{Font, Ui};

use crate::{
    constants::TABLE_VISIBLE, evaluation, model::State, numbers::format_number,
    sequence_names::name, strings, table,
};

pub(crate) fn draw(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    let theme = ui.theme;
    let start_row = state.table_offset;
    let rows = table::row_count(state.table_start, state.table_end);
    let end_row = (start_row + TABLE_VISIBLE as i32 - 1).min(rows - 1);
    ui.column().grow(1).padding(8, 4).gap(3).show(|ui| {
        draw_header(ui, state);
        for row in start_row..=end_row {
            let n = table::n_at(state.table_start, row);
            ui.row().gap(2).show(|ui| {
                let row_background = if row % 2 == 0 {
                    theme.surface
                } else {
                    theme.background
                };
                ui.row()
                    .width(42)
                    .background(if state.table_column == 0 && state.table_row == row {
                        theme.track
                    } else {
                        row_background
                    })
                    .radius(4)
                    .padding(5, 3)
                    .show(|ui| {
                        ui.text(&n.to_string()).font(Font::SmallStrong);
                    });
                for index in 0..state.sequences.len() {
                    let value = evaluation::value(state, index, n);
                    ui.row()
                        .background(
                            if state.table_column == index + 1 && state.table_row == row {
                                theme.track
                            } else {
                                row_background
                            },
                        )
                        .radius(4)
                        .padding(5, 3)
                        .grow(1)
                        .show(|ui| {
                            ui.text(&format_number(value)).font(Font::Small);
                        });
                }
            });
        }
        if state.sequences.is_empty() {
            ui.text(strings.no_values)
                .font(Font::Small)
                .color(theme.secondary);
        }
    });
}

fn draw_header(ui: &mut Ui, state: &State) {
    let theme = ui.theme;
    ui.row().gap(2).show(|ui| {
        ui.row()
            .width(42)
            .background(theme.track)
            .radius(4)
            .padding(5, 3)
            .show(|ui| {
                ui.text("n").font(Font::SmallStrong);
            });
        for index in 0..state.sequences.len() {
            ui.row()
                .background(theme.track)
                .radius(4)
                .padding(5, 3)
                .grow(1)
                .show(|ui| {
                    ui.text(name(index)).font(Font::SmallStrong);
                });
        }
    });
}
