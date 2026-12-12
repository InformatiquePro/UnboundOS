// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, vec::Vec};
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    model::{Modal, SequenceKind, State},
    numbers::format_number,
    sequence_names::{initial_label, name},
    strings,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    sequence: usize,
    mut row: usize,
) {
    let Some(current) = state.sequences.get(sequence) else {
        return;
    };
    let kind = current.kind;
    let visible = current.visible;
    let initial_0 = initial_label(sequence, 0);
    let initial_1 = initial_label(sequence, 1);
    let mut labels: Vec<&str> = Vec::new();
    labels.push(if visible { strings.hide } else { strings.show });
    labels.push(strings.edit);
    if kind.is_recursive() {
        labels.push(initial_0.as_str());
    }
    if kind == SequenceKind::Recursive2 {
        labels.push(initial_1.as_str());
    }
    labels.push(strings.delete);
    row = row.min(labels.len() - 1);

    let theme = ui.theme;
    let title = format!("{} - {}", name(sequence), strings.options);
    let mut confirm = false;
    let mut cancel = false;
    ui.overlay(Align::Center)
        .width(270)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(4)
        .show(|ui| {
            cancel = ui.take(Key::Back);
            if ui.take(Key::Up) {
                row = row.saturating_sub(1);
            }
            if ui.take(Key::Down) {
                row = (row + 1).min(labels.len() - 1);
            }
            confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            ui.text(&title).font(Font::TitleStrong);
            for (index, label) in labels.iter().enumerate() {
                ui.row()
                    .background(if index == row {
                        theme.accent
                    } else {
                        theme.track
                    })
                    .radius(8)
                    .padding(8, 5)
                    .show(|ui| {
                        ui.text(label)
                            .font(Font::BodyStrong)
                            .color(if index == row {
                                theme.background
                            } else {
                                theme.text
                            });
                    });
            }
        });

    if cancel {
        return;
    }
    if !confirm {
        state.modal = Modal::Options { sequence, row };
        return;
    }
    if row == labels.len() - 1 {
        state.modal = Modal::ConfirmDelete {
            sequence,
            selected: 0,
        };
        return;
    }
    match row {
        0 => {
            state.sequences[sequence].visible = !visible;
            state.graph_auto = true;
        }
        1 => {
            state.selected = sequence;
            state.cursor = state.sequences[sequence].text.len();
            state.editing = true;
        }
        2 if kind.is_recursive() => open_initials(state, sequence, 0),
        3 if kind == SequenceKind::Recursive2 => open_initials(state, sequence, 1),
        _ => {}
    }
}

fn open_initials(state: &mut State, sequence: usize, field: usize) {
    let values = state.sequences[sequence].initial;
    state.modal = Modal::Initials {
        sequence,
        field,
        values,
        buffer: format_number(values[field]),
    };
}
