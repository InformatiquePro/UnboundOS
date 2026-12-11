use alloc::format;

use graphite_ui::{Align, Font, Icon, Ui, color::AMBER_600};
use librecalc_abi::Key;

use crate::{
    app::{AppState, Modal, ToolboxTab},
    presets::{FORMULAS, FormulaPreset, TARGET_UNITS, UNIT_GROUPS},
    strings::tr,
};

pub fn render_modal(ui: &mut Ui, state: &mut AppState, en: bool) {
    let Modal::Toolbox { tab } = state.modal else {
        return;
    };

    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let secondary = ui.theme.secondary;
    let mut action = ModalAction::None;

    ui.overlay(Align::Center)
        .width(292)
        .background(surface)
        .radius(14)
        .padding(10, 8)
        .gap(6)
        .show(|ui| {
            ui.theme.surface = track;
            render_tabs(ui, en, &mut action);
            ui.column()
                .height(155)
                .scroll()
                .gap(4)
                .show(|ui| match tab {
                    ToolboxTab::Formulas => render_formulas(ui, en, secondary, &mut action),
                    ToolboxTab::ConvertTo => render_targets(ui, state, en, secondary, &mut action),
                    ToolboxTab::Units => render_units(ui, en, &mut action),
                });
            if ui.take(Key::Back) || ui.take(Key::Toolbox) {
                action = ModalAction::Close;
            }
        });
    ui.theme.surface = surface;
    apply_action(ui, state, action, en);
}

#[derive(Clone, Copy)]
enum ModalAction {
    None,
    Close,
    Clear,
    ClearTarget,
    Tab(ToolboxTab),
    Insert(&'static str),
    Target(&'static str),
    Preset(&'static FormulaPreset),
}

fn render_tabs(ui: &mut Ui, en: bool, action: &mut ModalAction) {
    ui.row().gap(4).show(|ui| {
        ui.button(tr(en, "Formules", "Formulas"))
            .on_click(|| *action = ModalAction::Tab(ToolboxTab::Formulas));
        ui.button("-> Conv")
            .on_click(|| *action = ModalAction::Tab(ToolboxTab::ConvertTo));
        ui.button(tr(en, "Unites", "Units"))
            .on_click(|| *action = ModalAction::Tab(ToolboxTab::Units));
        ui.button(tr(en, "Effacer", "Clear"))
            .on_click(|| *action = ModalAction::Clear);
    });
}

fn render_formulas(ui: &mut Ui, en: bool, secondary: u16, action: &mut ModalAction) {
    ui.text(tr(en, "Physique & Chimie", "Physics & Chemistry"))
        .font(Font::SmallStrong)
        .color(secondary);
    for formula in FORMULAS {
        let label = if en {
            formula.title_en
        } else {
            formula.title_fr
        };
        ui.list_row(Icon::ChevronRight, label, formula.formula_hint)
            .on_click(|| *action = ModalAction::Preset(formula));
    }
}

fn render_targets(
    ui: &mut Ui,
    state: &AppState,
    en: bool,
    secondary: u16,
    action: &mut ModalAction,
) {
    ui.text(tr(en, "Convertir le resultat vers :", "Convert result to:"))
        .font(Font::SmallStrong)
        .color(secondary);
    if state.target_unit.is_some() {
        ui.list_row(
            Icon::CircleDashed,
            tr(
                en,
                "Retirer la conversion cible",
                "Remove target conversion",
            ),
            "",
        )
        .on_click(|| *action = ModalAction::ClearTarget);
    }
    for unit in TARGET_UNITS {
        ui.list_row(Icon::ChevronRight, &format!("-> {unit}"), "")
            .on_click(|| *action = ModalAction::Target(unit));
    }
}

fn render_units(ui: &mut Ui, en: bool, action: &mut ModalAction) {
    for (group_fr, group_en, units) in UNIT_GROUPS {
        ui.text(if en { group_en } else { group_fr })
            .font(Font::SmallStrong)
            .color(AMBER_600);
        for unit in *units {
            ui.button(unit)
                .on_click(|| *action = ModalAction::Insert(unit));
        }
    }
}

fn apply_action(ui: &mut Ui, state: &mut AppState, action: ModalAction, en: bool) {
    match action {
        ModalAction::None => return,
        ModalAction::Tab(tab) => {
            state.modal = Modal::Toolbox { tab };
            ui.set_focus(0);
            return;
        }
        ModalAction::Clear => state.clear(en),
        ModalAction::ClearTarget => state.clear_target(en),
        ModalAction::Insert(unit) => state.append_unit(unit, en),
        ModalAction::Target(unit) => state.set_target(unit, en),
        ModalAction::Preset(preset) => state.load_preset(preset, en),
        ModalAction::Close => {}
    }
    state.modal = Modal::None;
    ui.set_focus(0);
}
