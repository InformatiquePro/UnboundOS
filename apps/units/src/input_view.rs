use graphite_ui::{Font, Ui, color::AMBER_600};
use librecalc_abi::Key;

use crate::{
    app::{AppState, Modal, ToolboxTab},
    strings::tr,
};

pub fn render_editor_and_handle(ui: &mut Ui, state: &mut AppState, en: bool) {
    let surface = ui.theme.surface;
    let secondary = ui.theme.secondary;
    let focused = ui
        .column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(3)
        .show(|ui| {
            ui.text(tr(en, "Grandeur a convertir", "Quantity to convert"))
                .font(Font::SmallStrong)
                .color(AMBER_600);
            if state.editor.text().is_empty() {
                ui.text(tr(en, "Ex. 2 h 30 min", "E.g. 2 h 30 min"))
                    .color(secondary);
            } else {
                ui.text(&state.editor.display()).font(Font::BodyStrong);
            }
        })
        .focused;
    if !focused {
        return;
    }
    if ui.take(Key::Left) {
        state.editor.move_left();
    } else if ui.take(Key::Right) {
        state.editor.move_right();
    } else if ui.take(Key::Backspace) {
        state.backspace(en);
    } else if ui.take(Key::EXE) {
        if !state.editor.text().trim().is_empty() {
            state.modal = Modal::Toolbox {
                tab: ToolboxTab::ConvertTo,
            };
            ui.set_focus(0);
        }
    } else if let Some(character) = ui.typed() {
        state.insert(character.encode_utf8(&mut [0; 4]), en);
    }
}

pub fn render_empty(ui: &mut Ui, surface: u16, secondary: u16, en: bool) {
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(4)
        .show(|ui| {
            ui.text(tr(
                en,
                "1. Saisissez une valeur et son unite",
                "1. Enter a value and unit",
            ))
            .font(Font::SmallStrong);
            ui.text(tr(
                en,
                "2. Choisissez l'unite cible avec EXE",
                "2. Choose the target unit with EXE",
            ))
            .font(Font::Small)
            .color(secondary);
            ui.text(tr(
                en,
                "Les formules restent dans Toolbox.",
                "Formulas remain in Toolbox.",
            ))
            .font(Font::Small)
            .color(secondary);
        });
}
