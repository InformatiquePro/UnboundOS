use alloc::{format, string::String};

use graphite_ui::{Align, Font, Icon, Ui};
use librecalc_abi::Key;

use crate::{
    app::{AppState, Modal},
    editor::format_species_part,
    elements::{ELEMENTS, matches_query},
    presets::{EQUATION_PRESETS, FREQUENT_ITEMS},
    view::{is_french, tr},
};

enum ModalAction {
    None,
    Close,
    Toolbox,
    Elements,
    Clear,
    Insert(&'static str),
    Load(&'static str),
    Configure(&'static str),
    InsertConfigured { token: String, glue: bool },
}

pub fn render_modal(ui: &mut Ui, state: &mut AppState) {
    let action = match &mut state.modal {
        Modal::None => ModalAction::None,
        Modal::Toolbox => render_toolbox(ui),
        Modal::Elements { query } => render_elements(ui, query),
        Modal::AtomConfig {
            symbol,
            count,
            charge,
        } => render_atom_config(ui, symbol, count, charge),
    };
    apply_action(ui, state, action);
}

fn render_toolbox(ui: &mut Ui) -> ModalAction {
    let strings = crate::strings::get();
    let french = is_french();
    let mut action = ModalAction::None;
    panel(ui, 185, |ui| {
        ui.text(strings.toolbox_title).font(Font::TitleStrong);
        ui.list_row(Icon::Folder, strings.all_elements, "")
            .on_click(|| action = ModalAction::Elements);
        ui.list_row(
            Icon::CircleDashed,
            tr(french, "Tout effacer", "Clear all"),
            "",
        )
        .on_click(|| action = ModalAction::Clear);
        ui.text(tr(french, "Exemples", "Examples"))
            .font(Font::SmallStrong);
        for preset in &EQUATION_PRESETS {
            let title = if french {
                preset.title_fr
            } else {
                preset.title_en
            };
            ui.list_row(Icon::ChevronRight, title, "")
                .on_click(|| action = ModalAction::Load(preset.equation));
        }
        ui.text(tr(french, "Insertion rapide", "Quick insert"))
            .font(Font::SmallStrong);
        for item in FREQUENT_ITEMS {
            ui.button(item)
                .on_click(|| action = ModalAction::Insert(item));
        }
        if ui.take(Key::Back) || ui.take(Key::Toolbox) {
            action = ModalAction::Close;
        }
    });
    action
}

fn render_elements(ui: &mut Ui, query: &mut String) -> ModalAction {
    let strings = crate::strings::get();
    let mut action = ModalAction::None;
    panel(ui, 155, |ui| {
        ui.text(strings.elements_title).font(Font::TitleStrong);
        ui.text_field(strings.search, query)
            .on_change(|value| *query = value);
        for element in ELEMENTS
            .iter()
            .filter(|element| matches_query(element, query))
            .take(25)
        {
            let label = format!("{} - {}", element.symbol, element.name());
            let number = format!("Z={}", element.z);
            ui.list_row(Icon::ChevronRight, &label, &number)
                .on_click(|| action = ModalAction::Configure(element.symbol));
        }
        if ui.take(Key::Back) {
            action = ModalAction::Toolbox;
        }
    });
    action
}

fn render_atom_config(
    ui: &mut Ui,
    symbol: &&'static str,
    count: &mut u8,
    charge: &mut i8,
) -> ModalAction {
    let strings = crate::strings::get();
    let french = is_french();
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let mut action = ModalAction::None;
    panel(ui, 180, |ui| {
        ui.text(tr(french, "Indice et charge", "Subscript and charge"))
            .font(Font::TitleStrong);
        let preview = format_species_part(symbol, *count, *charge);
        ui.row().align(Align::Center).show(|ui| {
            ui.spacer();
            ui.text(&preview).font(Font::TitleStrong).color(accent);
            ui.spacer();
        });
        ui.slider(
            tr(french, "Indice (atomes)", "Subscript (atoms)"),
            i16::from(*count - 1),
            11,
        )
        .on_change(|value| *count = (value + 1) as u8);
        ui.slider(strings.electrons, i16::from(*charge + 4), 10)
            .on_change(|value| *charge = (value - 4) as i8);
        ui.text(tr(
            french,
            "Coller pour completer une molecule existante.",
            "Append to complete an existing molecule.",
        ))
        .font(Font::Small)
        .color(secondary);
        ui.button(tr(french, "Coller a la molecule", "Append to molecule"))
            .on_click(|| {
                action = ModalAction::InsertConfigured {
                    token: preview.clone(),
                    glue: true,
                }
            });
        ui.button(strings.insert_equation).on_click(|| {
            action = ModalAction::InsertConfigured {
                token: preview,
                glue: false,
            }
        });
        if ui.take(Key::Back) {
            action = ModalAction::Elements;
        }
    });
    action
}

fn panel(ui: &mut Ui, height: i16, content: impl FnOnce(&mut Ui)) {
    let surface = ui.theme.surface;
    let track = ui.theme.track;
    ui.overlay(Align::Center)
        .width(280)
        .background(surface)
        .radius(14)
        .padding(12, 10)
        .gap(6)
        .show(|ui| {
            ui.theme.surface = track;
            ui.column().height(height).scroll().gap(4).show(content);
        });
    ui.theme.surface = surface;
}

fn apply_action(ui: &mut Ui, state: &mut AppState, action: ModalAction) {
    match action {
        ModalAction::None => return,
        ModalAction::Close => state.modal = Modal::None,
        ModalAction::Toolbox => state.modal = Modal::Toolbox,
        ModalAction::Elements => {
            state.modal = Modal::Elements {
                query: String::new(),
            }
        }
        ModalAction::Clear => {
            state.clear();
            state.modal = Modal::None;
        }
        ModalAction::Insert(token) => {
            state.editor.insert_token(token, false);
            state.input_changed();
            state.modal = Modal::None;
        }
        ModalAction::Load(equation) => {
            state.replace_equation(equation);
            state.modal = Modal::None;
        }
        ModalAction::Configure(symbol) => {
            state.modal = Modal::AtomConfig {
                symbol,
                count: 1,
                charge: 0,
            };
        }
        ModalAction::InsertConfigured { token, glue } => {
            state.editor.insert_token(&token, glue);
            state.input_changed();
            state.modal = Modal::None;
        }
    }
    ui.set_focus(0);
}
