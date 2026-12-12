// SPDX-License-Identifier: GPL-3.0-only

use alloc::format;
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    model::{Modal, SequenceKind, State},
    numbers::{format_number, parse_number},
    sequence_names::initial_label,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    sequence: usize,
    mut field: usize,
    mut values: [f64; 2],
    mut buffer: alloc::string::String,
) {
    let Some(kind) = state.sequences.get(sequence).map(|sequence| sequence.kind) else {
        return;
    };
    let field_count = if kind == SequenceKind::Recursive2 {
        2
    } else {
        1
    };
    field = field.min(field_count - 1);
    let theme = ui.theme;
    let mut confirm = false;
    let mut cancel = false;
    let mut previous = false;
    let mut next = false;
    ui.overlay(Align::Center)
        .width(260)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(5)
        .show(|ui| {
            cancel = ui.take(Key::Back);
            confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            previous = ui.take(Key::Up) || ui.take(Key::Left);
            next = ui.take(Key::Down) || ui.take(Key::Right);
            if ui.take(Key::Backspace) {
                buffer.pop();
            }
            while let Some(character) = ui.typed() {
                if (character.is_ascii_digit()
                    || matches!(character, '.' | ',' | '-' | '+' | 'e' | 'E'))
                    && buffer.len() < 20
                {
                    buffer.push(character);
                }
            }
            ui.text(&initial_label(sequence, field))
                .font(Font::TitleStrong)
                .color(theme.accent);
            ui.text(&format!("{buffer}|"))
                .font(Font::TitleStrong)
                .color(theme.text);
        });

    if cancel {
        return;
    }
    if confirm {
        if let Some(value) = parse_number(&buffer) {
            values[field] = value;
            state.sequences[sequence].initial = values;
            state.graph_auto = true;
        }
        return;
    }
    if previous || next {
        if let Some(value) = parse_number(&buffer) {
            values[field] = value;
        }
        field = if previous {
            field.saturating_sub(1)
        } else {
            (field + 1).min(field_count - 1)
        };
        buffer = format_number(values[field]);
    }
    state.modal = Modal::Initials {
        sequence,
        field,
        values,
        buffer,
    };
}
