// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    modals::is_numeric_character,
    model::{Modal, State},
    numbers::{format_number, normalize_values, parse_number},
    strings,
};

fn apply_value(values: &mut [f64; 3], field: usize, text: &str) {
    let Some(value) = parse_number(text) else {
        return;
    };
    if field < 2 || value > 0.0 {
        values[field.min(2)] = value;
    }
}

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    mut field: usize,
    mut buffer: String,
) {
    let theme = ui.theme;
    let mut values = [state.table_start, state.table_end, state.table_step];
    let mut close = false;
    let labels = [strings.x_start, strings.x_end, strings.step];
    ui.overlay(Align::Center)
        .width(260)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(4)
        .show(|ui| {
            close = ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE);
            let previous = ui.take(Key::Up) || ui.take(Key::Left);
            let next = ui.take(Key::Down) || ui.take(Key::Right);
            if ui.take(Key::Backspace) {
                buffer.pop();
            }
            while let Some(character) = ui.typed() {
                if is_numeric_character(character) && buffer.len() < 20 {
                    buffer.push(character);
                }
            }
            if previous || next {
                apply_value(&mut values, field, &buffer);
                field = if previous {
                    field.saturating_sub(1)
                } else {
                    (field + 1).min(2)
                };
                buffer = format_number(values[field]);
            }
            ui.text(strings.table_settings).font(Font::TitleStrong);
            for (index, value) in values.iter().enumerate() {
                let active = index == field;
                let value = if active {
                    format!("{buffer}|")
                } else {
                    format_number(*value)
                };
                ui.row()
                    .background(if active { theme.track } else { theme.surface })
                    .radius(8)
                    .padding(8, 4)
                    .gap(8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(labels[index])
                            .font(Font::SmallStrong)
                            .color(theme.secondary)
                            .grow(1);
                        ui.text(&value).font(Font::BodyStrong).color(if active {
                            theme.accent
                        } else {
                            theme.text
                        });
                    });
            }
        });
    if close {
        apply_value(&mut values, field, &buffer);
        normalize_values(&mut values);
        state.table_start = values[0];
        state.table_end = values[1];
        state.table_step = values[2];
        state.table_offset = 0;
    } else {
        state.table_start = values[0];
        state.table_end = values[1];
        state.table_step = values[2];
        state.modal = Modal::TableSettings(field, buffer);
    }
}
