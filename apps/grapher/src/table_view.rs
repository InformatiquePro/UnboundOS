// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Ui};
use librecalc_math::AngleMode;

use crate::{
    constants::{COLORS, NAMES, TABLE_VISIBLE},
    model::State,
    numbers::{format_number, table_row_count},
    strings,
    view::has_expression,
};

pub(crate) fn draw(ui: &mut Ui, state: &State, strings: &strings::Strings, angle: AngleMode) {
    let theme = ui.theme;
    let rows = table_row_count(state.table_start, state.table_end, state.table_step);
    let offset = state.table_offset.min(rows.saturating_sub(TABLE_VISIBLE));
    ui.column().grow(1).padding(6, 4).gap(2).show(|ui| {
        ui.row()
            .background(theme.surface)
            .radius(8)
            .padding(8, 4)
            .gap(6)
            .align(Align::Center)
            .show(|ui| {
                ui.text(&format!(
                    "{}: {}",
                    strings.x_start,
                    format_number(state.table_start)
                ))
                .font(Font::Small)
                .color(theme.secondary);
                ui.text(&format!(
                    "{}: {}",
                    strings.x_end,
                    format_number(state.table_end)
                ))
                .font(Font::Small)
                .color(theme.secondary);
                ui.text(&format!(
                    "{}: {}",
                    strings.step,
                    format_number(state.table_step)
                ))
                .font(Font::Small)
                .color(theme.secondary);
            });
        if !has_expression(state) {
            ui.text(strings.no_function)
                .font(Font::Small)
                .color(theme.secondary);
            return;
        }
        draw_header(ui, state);
        for row in 0..TABLE_VISIBLE.min(rows) {
            let x = state.table_start + (offset + row) as f64 * state.table_step;
            ui.row().gap(4).show(|ui| {
                ui.text(&format_number(x)).font(Font::Small).grow(1);
                for function in &state.functions {
                    if function.text.trim().is_empty() {
                        continue;
                    }
                    let value = function
                        .compiled
                        .as_ref()
                        .map(|compiled| {
                            librecalc_math::run_f64(&state.ctx, compiled, x, 0.0, 0.0, angle)
                        })
                        .filter(|value| value.is_finite());
                    let text = value.map_or_else(|| String::from("-"), format_number);
                    ui.text(&text).font(Font::Small).grow(1);
                }
            });
        }
    });
}

fn draw_header(ui: &mut Ui, state: &State) {
    ui.row().gap(4).show(|ui| {
        ui.text("x").font(Font::SmallStrong).grow(1);
        for (index, function) in state.functions.iter().enumerate() {
            if function.text.trim().is_empty() {
                continue;
            }
            ui.text(&format!("{}(x)", NAMES[index]))
                .font(Font::SmallStrong)
                .color(COLORS[index])
                .grow(1);
        }
    });
}
