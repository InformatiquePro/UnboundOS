// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    model::{SequenceKind, State},
    sequences, strings,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    mut selected: usize,
) {
    let theme = ui.theme;
    let labels = [strings.explicit, strings.recursive_1, strings.recursive_2];
    let mut confirm = false;
    let mut cancel = false;
    ui.overlay(Align::Center)
        .width(280)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(4)
        .show(|ui| {
            cancel = ui.take(Key::Back);
            if ui.take(Key::Up) {
                selected = selected.saturating_sub(1);
            }
            if ui.take(Key::Down) {
                selected = (selected + 1).min(labels.len() - 1);
            }
            confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            ui.text(strings.add_sequence).font(Font::TitleStrong);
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
        let kind = match selected {
            1 => SequenceKind::Recursive1,
            2 => SequenceKind::Recursive2,
            _ => SequenceKind::Explicit,
        };
        sequences::add(state, kind);
    } else if !cancel {
        state.modal = crate::model::Modal::AddKind(selected);
    }
}
