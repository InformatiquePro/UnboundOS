use alloc::{format, string::String};

use graphite_ui::{Align, Font, Icon, Ui, color::*};
use librecalc_abi::Key;

use crate::{
    app::{AppState, Modal, ToolboxTab},
    error::EvalError,
    strings::tr,
};

pub fn render_app(ui: &mut Ui, state: &mut AppState) {
    let en = librecalc_abi::setting(librecalc_abi::setting::LANGUAGE) == Ok(1);
    handle_global_keys(ui, state);

    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;
    let mut quick_target: Option<String> = None;

    ui.status_bar(tr(en, "Unites & Physique", "Units & Physics"));
    ui.column()
        .scroll()
        .grow(1)
        .padding(10, 4)
        .gap(8)
        .show(|ui| {
            crate::input_view::render_editor_and_handle(ui, state, en);

            render_action_bar(ui, state, en);
            match &state.result {
                Some(Ok(output)) => {
                    render_result(ui, state, output, accent, secondary, &mut quick_target, en)
                }
                Some(Err(error)) => render_error(ui, *error, surface, secondary, en),
                None => crate::input_view::render_empty(ui, surface, secondary, en),
            }
        });

    if let Some(unit) = quick_target {
        state.set_target(&unit, en);
    }
    ui.hints(&[
        ("EXE", tr(en, "Choisir la cible", "Choose target")),
        ("Toolbox", tr(en, "Unites / Formules", "Units / Formulas")),
        ("Back", tr(en, "Quitter", "Exit")),
    ]);
    crate::modals::render_modal(ui, state, en);
}

fn handle_global_keys(ui: &mut Ui, state: &mut AppState) {
    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }
    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        state.modal = Modal::Toolbox {
            tab: ToolboxTab::Units,
        };
        ui.set_focus(0);
    }
}

fn render_action_bar(ui: &mut Ui, state: &mut AppState, en: bool) {
    let convert_label = state.target_unit.as_ref().map_or_else(
        || String::from(tr(en, "Choisir cible", "Choose target")),
        |target| format!("-> {target}"),
    );
    ui.row().gap(6).show(|ui| {
        ui.button(tr(en, "Unites", "Units")).on_click(|| {
            state.modal = Modal::Toolbox {
                tab: ToolboxTab::Units,
            };
            ui.set_focus(0);
        });
        ui.button(&convert_label).on_click(|| {
            state.modal = Modal::Toolbox {
                tab: ToolboxTab::ConvertTo,
            };
            ui.set_focus(0);
        });
        ui.button(tr(en, "Formules", "Formulas")).on_click(|| {
            state.modal = Modal::Toolbox {
                tab: ToolboxTab::Formulas,
            };
            ui.set_focus(0);
        });
    });
}

fn render_result(
    ui: &mut Ui,
    state: &AppState,
    output: &crate::conversion::EvalOutput,
    accent: u16,
    secondary: u16,
    quick_target: &mut Option<String>,
    en: bool,
) {
    if let Some(target) = &output.explicit_target {
        section_card(ui, &state.full_expression(), VIOLET_500, |ui| {
            value_row(
                ui,
                &target.formatted_value,
                &target.unit_label,
                accent,
                Font::TitleStrong,
            );
        });
    }

    if !output.input_unit_suggestions.is_empty() {
        section_card(
            ui,
            tr(en, "Unites saisies", "Input units"),
            AMBER_600,
            |ui| {
                for item in &output.input_unit_suggestions {
                    conversion_row(ui, item, accent, quick_target);
                }
            },
        );
    }

    section_card(ui, output.dimension_name, EMERALD_600, |ui| {
        ui.row().gap(6).align(Align::Center).show(|ui| {
            ui.text(&output.si_value).font(Font::BodyStrong);
            ui.text(&output.si_unit)
                .font(Font::SmallStrong)
                .color(secondary);
            ui.text("(SI)").font(Font::Small).color(secondary);
        });
    });

    if !output.suggestions.is_empty() {
        section_card(
            ui,
            tr(en, "Autres conversions", "Other conversions"),
            accent,
            |ui| {
                for item in &output.suggestions {
                    conversion_row(ui, item, accent, quick_target);
                }
            },
        );
    }
}

fn conversion_row(
    ui: &mut Ui,
    item: &crate::conversion::ConversionItem,
    accent: u16,
    quick_target: &mut Option<String>,
) {
    let unit = item.unit_label.clone();
    ui.row().gap(6).align(Align::Center).show(|ui| {
        value_row(
            ui,
            &item.formatted_value,
            &item.unit_label,
            accent,
            Font::BodyStrong,
        );
        ui.spacer();
        ui.button("->")
            .on_click(|| *quick_target = Some(unit.clone()));
    });
}

fn value_row(ui: &mut Ui, value: &str, unit: &str, color: u16, font: Font) {
    ui.text(value).font(font).color(color);
    ui.text(unit).font(Font::SmallStrong);
}

fn render_error(ui: &mut Ui, error: EvalError, surface: u16, secondary: u16, en: bool) {
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(3)
        .show(|ui| {
            ui.row().gap(8).align(Align::Center).show(|ui| {
                ui.icon(Icon::CircleDashed).size(16).color(AMBER_600);
                ui.text(error.message(en))
                    .font(Font::SmallStrong)
                    .color(secondary);
            });
            if matches!(error, EvalError::IncompatibleTargetUnit) {
                ui.text(tr(
                    en,
                    "Choisissez une unite de meme grandeur.",
                    "Choose a unit of the same quantity.",
                ))
                .font(Font::Small)
                .color(secondary);
            }
        });
}

pub fn section_card(ui: &mut Ui, title: &str, badge_color: u16, content: impl FnOnce(&mut Ui)) {
    let surface = ui.theme.surface;
    ui.column()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(4)
        .show(|ui| {
            ui.text(title).font(Font::SmallStrong).color(badge_color);
            content(ui);
        });
}
