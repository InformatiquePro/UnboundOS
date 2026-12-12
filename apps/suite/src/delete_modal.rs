// SPDX-License-Identifier: GPL-3.0-only

use alloc::format;
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    model::{Modal, State},
    sequence_names::name,
    sequences, strings,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    sequence: usize,
    mut selected: usize,
) {
    if sequence >= state.sequences.len() {
        return;
    }
    let theme = ui.theme;
    let title = format!("{} {} ?", strings.delete, name(sequence));
    let labels = [strings.cancel, strings.delete];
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
            if ui.take(Key::Up) || ui.take(Key::Left) {
                selected = selected.saturating_sub(1);
            }
            if ui.take(Key::Down) || ui.take(Key::Right) {
                selected = (selected + 1).min(labels.len() - 1);
            }
            confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            ui.text(&title).font(Font::TitleStrong);
            for (index, label) in labels.iter().enumerate() {
                ui.row()
                    .background(if index == selected {
                        theme.accent
                    } else {
                        theme.track
                    })
                    .radius(8)
                    .padding(8, 5)
                    .show(|ui| {
                        ui.text(label)
                            .font(Font::BodyStrong)
                            .color(if index == selected {
                                theme.background
                            } else {
                                theme.text
                            });
                    });
            }
        });
    if confirm {
        if selected == 1 {
            sequences::remove(state, sequence);
        }
    } else if !cancel {
        state.modal = Modal::ConfirmDelete { sequence, selected };
    }
}
