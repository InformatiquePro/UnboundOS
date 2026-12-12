// SPDX-License-Identifier: GPL-3.0-only

use alloc::format;
use graphite_ui::{Align, Font, Ui, color::ROSE_500};

use crate::{
    constants::{COLORS, MAX_SEQUENCES},
    model::{SequenceKind, State},
    numbers::format_number,
    sequence_names::{initial_label, name},
    strings,
};

pub(crate) fn draw(ui: &mut Ui, state: &State, strings: &strings::Strings) {
    let theme = ui.theme;
    ui.column()
        .scroll()
        .grow(1)
        .padding(8, 4)
        .gap(4)
        .show(|ui| {
            if state.sequences.is_empty() {
                ui.text(strings.empty)
                    .font(Font::BodyStrong)
                    .color(theme.secondary);
                ui.text(strings.add_hint)
                    .font(Font::Small)
                    .color(theme.secondary);
            }
            for (index, sequence) in state.sequences.iter().enumerate() {
                let selected = state.selected == index;
                let mut expression = sequence.text.clone();
                if selected && state.editing {
                    let cursor = state.cursor.min(expression.len());
                    if expression.is_char_boundary(cursor) {
                        expression.insert(cursor, '|');
                    }
                }
                let equation = sequence.kind.equation(name(index), &expression);
                ui.row()
                    .background(if selected { theme.track } else { theme.surface })
                    .radius(8)
                    .padding(8, 5)
                    .gap(8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.column()
                            .width(8)
                            .height(8)
                            .radius(4)
                            .background(COLORS[index])
                            .show(|_| {});
                        ui.column().grow(1).gap(2).show(|ui| {
                            ui.text(&equation)
                                .font(Font::BodyStrong)
                                .color(if selected { theme.accent } else { theme.text });
                            draw_details(ui, state, index, strings);
                        });
                        if !sequence.valid && !sequence.text.trim().is_empty() {
                            ui.text("!").font(Font::BodyStrong).color(ROSE_500);
                        }
                    });
                if selected && !sequence.valid && !sequence.text.trim().is_empty() {
                    ui.row().padding(24, 0).show(|ui| {
                        ui.text(strings.invalid_expression)
                            .font(Font::Small)
                            .color(ROSE_500);
                    });
                }
            }
            if state.sequences.len() < MAX_SEQUENCES {
                let selected = state.selected >= state.sequences.len();
                ui.row()
                    .background(if selected { theme.track } else { theme.surface })
                    .radius(8)
                    .padding(8, 5)
                    .gap(8)
                    .show(|ui| {
                        ui.text("+").font(Font::TitleStrong).color(theme.accent);
                        ui.text(strings.add_sequence).font(Font::BodyStrong);
                    });
            }
        });
}

fn draw_details(ui: &mut Ui, state: &State, index: usize, strings: &strings::Strings) {
    let sequence = &state.sequences[index];
    let theme = ui.theme;
    if sequence.kind == SequenceKind::Explicit {
        ui.text(strings.explicit)
            .font(Font::Small)
            .color(theme.secondary);
        return;
    }
    ui.text(&format!(
        "{} = {}",
        initial_label(index, 0),
        format_number(sequence.initial[0])
    ))
    .font(Font::BodyStrong)
    .color(theme.text);
    if sequence.kind == SequenceKind::Recursive2 {
        ui.text(&format!(
            "{} = {}",
            initial_label(index, 1),
            format_number(sequence.initial[1])
        ))
        .font(Font::BodyStrong)
        .color(theme.text);
    }
}
