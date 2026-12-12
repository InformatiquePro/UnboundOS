// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    constants::{TEMPLATE_WINDOW, TEMPLATES},
    editor,
    model::{Modal, State},
    strings,
};

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    mut selected: usize,
) {
    let theme = ui.theme;
    let mut chosen = false;
    let mut close = false;
    ui.overlay(Align::Center)
        .width(270)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(4)
        .show(|ui| {
            close = ui.take(Key::Back);
            if ui.take(Key::Up) {
                selected = selected.saturating_sub(1);
            }
            if ui.take(Key::Down) && selected + 1 < TEMPLATES.len() {
                selected += 1;
            }
            chosen = ui.take(Key::OK) || ui.take(Key::EXE);
            ui.text(strings.templates).font(Font::TitleStrong);
            let first = selected
                .saturating_sub(TEMPLATE_WINDOW / 2)
                .min(TEMPLATES.len().saturating_sub(TEMPLATE_WINDOW));
            for (index, template) in TEMPLATES
                .iter()
                .enumerate()
                .skip(first)
                .take(TEMPLATE_WINDOW)
            {
                let active = index == selected;
                let label = if template.is_empty() {
                    String::from(strings.blank)
                } else {
                    format!("f(x) = {template}")
                };
                ui.row()
                    .background(if active { theme.accent } else { theme.track })
                    .radius(8)
                    .padding(8, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(&label).font(Font::BodyStrong).color(if active {
                            theme.background
                        } else {
                            theme.text
                        });
                    });
            }
        });
    if chosen {
        editor::add_function(state, selected);
    } else if !close {
        state.modal = Modal::Templates(selected);
    }
}
