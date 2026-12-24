use graphite_ui::{Align, Font, Icon, Ui, color::*};
use librecalc_abi::Key;

use crate::{
    app::{AppState, Modal},
    error::AnalysisError,
};

pub fn render_app(ui: &mut Ui, state: &mut AppState) {
    handle_global_keys(ui, state);
    let strings = crate::strings::get();
    let french = is_french();
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;

    ui.status_bar(strings.app_name);
    ui.column()
        .scroll()
        .grow(1)
        .padding(10, 4)
        .gap(8)
        .show(|ui| {
            let focused = render_editor(ui, state);
            if focused {
                handle_editor_keys(ui, state);
            }
            ui.row().gap(6).show(|ui| {
                ui.button(tr(french, "Ajouter", "Add"))
                    .on_click(|| open_toolbox(ui, state));
                ui.button(tr(french, "Analyser", "Analyze")).on_click(|| {
                    state.analyze();
                    ui.set_focus(0);
                });
            });

            match &state.result {
                Some(Ok(result)) => {
                    if let Some(equation) = &result.balanced_equation {
                        section_card(
                            ui,
                            tr(french, "Equation equilibree", "Balanced equation"),
                            VIOLET_500,
                            |ui| _ = ui.text(equation).font(Font::BodyStrong),
                        );
                    }
                    if !result.pairs.is_empty() {
                        section_card(ui, strings.pairs, accent, |ui| {
                            for pair in &result.pairs {
                                ui.row().gap(6).align(Align::Center).show(|ui| {
                                    ui.text(&pair.ox).font(Font::BodyStrong).color(accent);
                                    ui.text("/").color(secondary);
                                    ui.text(&pair.red).font(Font::BodyStrong);
                                });
                            }
                        });
                        section_card(ui, strings.half_equations, EMERALD_600, |ui| {
                            for pair in &result.pairs {
                                ui.text(&pair.equation).font(Font::SmallStrong);
                            }
                        });
                    }
                    section_card(ui, strings.spectators, AMBER_600, |ui| {
                        if result.spectators.is_empty() {
                            ui.text(strings.none).font(Font::Small).color(secondary);
                        } else {
                            ui.text(&result.spectators.join(", "))
                                .font(Font::BodyStrong);
                        }
                    });
                }
                Some(Err(error)) => render_error(ui, *error, surface, secondary),
                None => render_empty(ui, surface, secondary, french),
            }
        });

    ui.hints(&[
        ("EXE", tr(french, "Fleche / Analyser", "Arrow / Analyze")),
        ("Toolbox", strings.hint_toolbox),
        ("Back", strings.hint_back),
    ]);
    crate::modals::render_modal(ui, state);
}

fn handle_global_keys(ui: &mut Ui, state: &mut AppState) {
    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }
    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        open_toolbox(ui, state);
    }
}

fn open_toolbox(ui: &mut Ui, state: &mut AppState) {
    state.modal = Modal::Toolbox;
    ui.set_focus(0);
}

fn render_editor(ui: &mut Ui, state: &AppState) -> bool {
    let surface = ui.theme.surface;
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let french = is_french();
    let (left, right) = state.editor.side_displays();
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(4)
        .show(|ui| {
            ui.text(tr(french, "Reactifs", "Reactants"))
                .font(Font::SmallStrong)
                .color(AMBER_600);
            ui.text(if left.is_empty() { "H2 + O2" } else { &left })
                .font(Font::BodyStrong)
                .color(if left.is_empty() { secondary } else { accent });
            ui.text("↓  ->").font(Font::SmallStrong).color(secondary);
            ui.text(tr(french, "Produits", "Products"))
                .font(Font::SmallStrong)
                .color(EMERALD_600);
            ui.text(if right.is_empty() { "H2O" } else { &right })
                .font(Font::BodyStrong)
                .color(if right.is_empty() { secondary } else { accent });
        })
        .focused
}

fn handle_editor_keys(ui: &mut Ui, state: &mut AppState) {
    if ui.take(Key::Left) {
        state.editor.move_left();
        return;
    }
    if ui.take(Key::Right) {
        state.editor.move_right();
        return;
    }
    let changed = if ui.take(Key::Backspace) {
        state.editor.backspace()
    } else if ui.take(Key::Plus) {
        state.editor.insert("+");
        true
    } else if ui.take(Key::Minus) {
        state.editor.insert("-");
        true
    } else if ui.take(Key::Power) {
        state.editor.insert("^");
        true
    } else if ui.take(Key::Pi) {
        state.editor.insert("=");
        true
    } else if ui.take(Key::EXE) {
        if !state.editor.has_arrow() {
            state.editor.insert(" -> ");
            state.input_changed();
            true
        } else {
            state.analyze();
            false
        }
    } else if let Some(character) = ui.typed() {
        state.editor.insert_typed(character);
        true
    } else {
        false
    };
    if changed {
        state.input_changed();
    }
}

fn render_empty(ui: &mut Ui, surface: u16, secondary: u16, french: bool) {
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(3)
        .show(|ui| {
            ui.text(tr(french, "Construisez la reaction", "Build the reaction"))
                .font(Font::SmallStrong);
            ui.text(tr(
                french,
                "EXE place la fleche, puis lance l'analyse.",
                "EXE inserts the arrow, then runs analysis.",
            ))
            .font(Font::Small)
            .color(secondary);
            ui.text(tr(
                french,
                "Toolbox ajoute elements, ions ou exemples.",
                "Toolbox adds elements, ions, or examples.",
            ))
            .font(Font::Small)
            .color(secondary);
        });
}

fn render_error(ui: &mut Ui, error: AnalysisError, surface: u16, secondary: u16) {
    ui.row()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(8)
        .align(Align::Center)
        .show(|ui| {
            ui.icon(Icon::CircleDashed).size(16).color(AMBER_600);
            ui.text(error_message(error))
                .font(Font::Small)
                .color(secondary);
        });
}

fn section_card(ui: &mut Ui, title: &str, color: u16, content: impl FnOnce(&mut Ui)) {
    let surface = ui.theme.surface;
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(4)
        .show(|ui| {
            ui.text(title).font(Font::SmallStrong).color(color);
            content(ui);
        });
}

fn error_message(error: AnalysisError) -> &'static str {
    let strings = crate::strings::get();
    match error {
        AnalysisError::MissingArrow | AnalysisError::MultipleArrows => strings.missing_arrow,
        AnalysisError::EmptySide => strings.empty_sides,
        AnalysisError::EmptySpecies => strings.empty_species,
        AnalysisError::UnclosedGroup => strings.unclosed,
        AnalysisError::UnexpectedGroupEnd | AnalysisError::UnknownElement => strings.unknown_symbol,
        AnalysisError::NoResult => strings.no_pair,
        AnalysisError::InvalidFormula
        | AnalysisError::InvalidCoefficient
        | AnalysisError::InvalidCharge
        | AnalysisError::NumberTooLarge => strings.invalid_formula,
    }
}

pub fn is_french() -> bool {
    crate::strings::get().none == "Aucune"
}

pub fn tr<'a>(french: bool, fr: &'a str, en: &'a str) -> &'a str {
    if french { fr } else { en }
}
