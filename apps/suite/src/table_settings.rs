// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    model::{Modal, State},
    numbers::parse_integer,
    strings, table, window,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    mut field: usize,
    start: String,
    end: String,
) {
    field = field.min(1);
    let mut values = [start, end];
    let theme = ui.theme;
    let mut confirm = false;
    let mut cancel = false;
    ui.overlay(Align::Center)
        .width(260)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(5)
        .show(|ui| {
            cancel = ui.take(Key::Back);
            confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            let previous = ui.take(Key::Up) || ui.take(Key::Left);
            let next = ui.take(Key::Down) || ui.take(Key::Right);
            if ui.take(Key::Backspace) {
                values[field].pop();
            }
            while let Some(character) = ui.typed() {
                if (character.is_ascii_digit() || matches!(character, '-' | '+'))
                    && values[field].len() < 11
                {
                    values[field].push(character);
                }
            }
            if previous {
                field = field.saturating_sub(1);
            }
            if next {
                field = (field + 1).min(1);
            }
            ui.text(strings.table_settings).font(Font::TitleStrong);
            for (index, (label, value)) in
                [(strings.n_start, &values[0]), (strings.n_end, &values[1])]
                    .iter()
                    .enumerate()
            {
                ui.row()
                    .background(if field == index {
                        theme.track
                    } else {
                        theme.surface
                    })
                    .radius(8)
                    .padding(8, 4)
                    .show(|ui| {
                        ui.text(label).font(Font::SmallStrong).grow(1);
                        let display = if field == index {
                            format!("{value}|")
                        } else {
                            (*value).clone()
                        };
                        ui.text(&display).font(Font::BodyStrong);
                    });
            }
        });

    if cancel {
        return;
    }
    if confirm {
        if let (Some(new_start), Some(new_end)) =
            (parse_integer(&values[0]), parse_integer(&values[1]))
        {
            state.table_start = new_start;
            state.table_end = new_end;
            state.table_row = 0;
            state.table_column = 0;
            state.table_offset = 0;
            table::normalize(state);
            window::reset(state);
        }
        return;
    }
    state.modal = Modal::TableSettings {
        field,
        start: values[0].clone(),
        end: values[1].clone(),
    };
}
