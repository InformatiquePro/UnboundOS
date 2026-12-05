// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod engine;

use alloc::{format, string::String};
use engine::{EvalOutput, evaluate};
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use librecalc_abi::{Key, setting};

librecalc_abi::app!("Units", main, graphite_ui::app_icon(Icon::Ruler, AMBER_600));

struct FormulaPreset {
    title_fr: &'static str,
    title_en: &'static str,
    formula_hint: &'static str,
        expr: &'static str,
        target: Option<&'static str>,
}

const FORMULAS: &[FormulaPreset] = &[
    FormulaPreset {
        title_fr: "Masse volumique : rho = m / V",
        title_en: "Density: rho = m / V",
        formula_hint: "g.cm-3",
            expr: "500 g / 250 mL",
            target: Some("g.cm-3"),
    },
FormulaPreset {
    title_fr: "Masse depuis rho : m = rho * V",
    title_en: "Mass from density: m = rho * V",
    formula_hint: "g",
        expr: "1.2 g.cm-3 * 500 mL",
        target: Some("g"),
},
FormulaPreset {
    title_fr: "Quantite de matiere : n = m / M",
    title_en: "Amount of substance: n = m / M",
    formula_hint: "mmol",
        expr: "18 g / 180 g.mol-1",
        target: Some("mmol"),
},
FormulaPreset {
    title_fr: "Quantite de matiere : n = C * V",
    title_en: "Amount of substance: n = C * V",
    formula_hint: "mmol",
        expr: "0.5 mol.L-1 * 200 mL",
        target: Some("mmol"),
},
FormulaPreset {
    title_fr: "Concentration molaire : C = n / V",
    title_en: "Molar concentration: C = n / V",
    formula_hint: "mol.L-1",
        expr: "25 mmol / 500 mL",
        target: Some("mol.L-1"),
},
FormulaPreset {
    title_fr: "Force : F = m * a (en Newton)",
    title_en: "Force: F = m * a (in Newton)",
    formula_hint: "N",
        expr: "75 kg * 9.81 m.s-2",
        target: Some("N"),
},
FormulaPreset {
    title_fr: "Pression : P = F / S",
    title_en: "Pressure: P = F / S",
    formula_hint: "bar",
        expr: "500 N / 25 cm2",
        target: Some("bar"),
},
FormulaPreset {
    title_fr: "Energie cinetique : Ec = 0.5*m*v^2",
    title_en: "Kinetic energy: Ek = 0.5*m*v^2",
    formula_hint: "kJ",
        expr: "0.5 * 1200 kg * (90 km/h)^2",
        target: Some("kJ"),
},
FormulaPreset {
    title_fr: "Vitesse moyenne : v = d / t",
    title_en: "Average speed: v = d / t",
    formula_hint: "km/h",
        expr: "10 km / 45 min",
        target: Some("km/h"),
},
];

const TARGET_UNITS: &[&str] = &[
    "m", "km", "cm", "mm",
"L", "cL", "dL", "mL", "cm3", "m3",
"g", "kg", "mg", "t",
"N", "kN", "mN",
"Pa", "hPa", "kPa", "bar",
"J", "kJ", "Wh", "kWh",
"m/s", "km/h",
"mol", "mmol", "mol.L-1", "mmol.L-1",
"g.cm-3", "kg.m-3", "g.L-1",
"degC", "K",
];

const UNIT_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Longueur & Surface",
     "Length & Area",
     &["mm", "cm", "m", "km", "cm2", "m2", "ha"],
    ),
(
    "Volume",
 "Volume",
 &["uL", "mL", "cL", "dL", "L", "cm3", "m3"],
),
(
    "Masse & Force (N)",
 "Mass & Force (N)",
 &["mg", "g", "kg", "t", "mN", "N", "kN", "m.s-2"],
),
(
    "Chimie (mol, rho)",
 "Chemistry (mol, rho)",
 &["mmol", "mol", "g.mol-1", "mol.L-1", "mmol.L-1", "g.cm-3", "kg.m-3"],
),
(
    "Vitesse & Temps",
 "Speed & Time",
 &["s", "min", "h", "m/s", "km/h"],
),
(
    "Energie, Pression & Elec",
 "Energy, Pressure & Elec",
 &["J", "kJ", "Wh", "W", "Pa", "hPa", "bar", "V", "A", "Ohm", "degC", "K"],
),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum ToolboxTab {
    Formulas,
    ConvertTo,
    Units,
}

enum Modal {
    None,
    Toolbox { tab: ToolboxTab },
}

struct State {
    expr: String,
    target_unit: Option<String>,
    result: Result<EvalOutput, &'static str>,
    modal: Modal,
}

fn tr<'a>(en: bool, fr: &'a str, eng: &'a str) -> &'a str {
    if en { eng } else { fr }
}

fn full_expression(state: &State) -> String {
    match &state.target_unit {
        Some(t) if !state.expr.contains("->") => format!("{} -> {}", state.expr, t),
        _ => state.expr.clone(),
    }
}

fn recompute(state: &mut State, en: bool) {
    let full = full_expression(state);
    state.result = evaluate(&full, en);
}

fn main() -> u32 {
    let initial = String::from("48m+8km");
    let en = librecalc_abi::setting(setting::LANGUAGE) == Ok(1);
    let mut state = State {
        result: evaluate(&initial, en),
        expr: initial,
        target_unit: None,
        modal: Modal::None,
    };
    graphite_ui::run(|ui| render_app(ui, &mut state))
}

fn render_app(ui: &mut Ui, state: &mut State) {
    let en = librecalc_abi::setting(setting::LANGUAGE) == Ok(1);

    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }

    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        state.modal = Modal::Toolbox {
            tab: ToolboxTab::Formulas,
        };
        ui.set_focus(0);
    }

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
        // 1. Champ de saisie natif (gere curseur, fleches et clavier sans desynchronisation)
        ui.text_field("Ex: 54m + 4km", &state.expr)
        .on_change(|next| {
            state.expr = next;
            recompute(state, en);
        });

        // 2. Barre d'acces rapide (Formules / Convertir -> / Unites)
        let conv_label = match &state.target_unit {
            Some(t) => format!("-> {}", t),
          None => String::from(tr(en, "-> Convertir", "-> Convert")),
        };
        ui.row().gap(6).show(|ui| {
            ui.button(tr(en, "Formules", "Formulas")).on_click(|| {
                state.modal = Modal::Toolbox {
                    tab: ToolboxTab::Formulas,
                };
                ui.set_focus(0);
            });
            ui.button(&conv_label).on_click(|| {
                state.modal = Modal::Toolbox {
                    tab: ToolboxTab::ConvertTo,
                };
                ui.set_focus(0);
            });
            ui.button(tr(en, "Unites", "Units")).on_click(|| {
                state.modal = Modal::Toolbox {
                    tab: ToolboxTab::Units,
                };
                ui.set_focus(0);
            });
        });

        // 3. Resultats
        match &state.result {
            Ok(out) => {
                // A. Conversion explicite demandee
                if let Some(target) = &out.explicit_target {
                    let header = full_expression(state);
                    section_card(ui, &header, VIOLET_500, |ui| {
                        ui.row().gap(6).align(Align::Center).show(|ui| {
                            ui.text(&target.formatted_val)
                            .font(Font::TitleStrong)
                            .color(accent);
                            ui.text(&target.unit_label).font(Font::BodyStrong);
                        });
                    });
                }

                // B. Suggestions automatiques basees sur les unites presentes dans l'expression
                if !out.input_unit_suggestions.is_empty() {
                    section_card(
                        ui,
                        tr(en, "Suggere (unites saisies)", "Suggested (input units)"),
                                 AMBER_600,
                                 |ui| {
                                     for item in &out.input_unit_suggestions {
                                         let unit_clone = item.unit_label.clone();
                                         ui.row().gap(6).align(Align::Center).show(|ui| {
                                             ui.text(&item.formatted_val)
                                             .font(Font::TitleStrong)
                                             .color(accent);
                                             ui.text(&item.unit_label).font(Font::BodyStrong);
                                             ui.spacer();
                                             ui.button("->").on_click(|| {
                                                 quick_target = Some(unit_clone.clone());
                                             });
                                         });
                                     }
                                 },
                    );
                }

                // C. Valeur dans le Systeme International (SI)
                section_card(ui, out.dim_name, EMERALD_600, |ui| {
                    ui.row().gap(6).align(Align::Center).show(|ui| {
                        ui.text(&out.si_value).font(Font::BodyStrong);
                        ui.text(&out.si_unit)
                        .font(Font::SmallStrong)
                        .color(secondary);
                        ui.text("(SI)").font(Font::Small).color(secondary);
                    });
                });

                // D. Autres conversions usuelles de meme dimension
                if !out.suggestions.is_empty() {
                    section_card(
                        ui,
                        tr(en, "Autres conversions", "Other conversions"),
                                 accent,
                                 |ui| {
                                     for item in &out.suggestions {
                                         let unit_clone = item.unit_label.clone();
                                         ui.row().gap(6).align(Align::Center).show(|ui| {
                                             ui.text(&item.formatted_val).font(Font::BodyStrong);
                                             ui.text(&item.unit_label)
                                             .font(Font::SmallStrong)
                                             .color(secondary);
                                             ui.spacer();
                                             ui.button("->").on_click(|| {
                                                 quick_target = Some(unit_clone.clone());
                                             });
                                         });
                                     }
                                 },
                    );
                }
            }
            Err(err) => {
                let msg = translate_error(en, err);
                ui.row()
                .focusable()
                .background(surface)
                .radius(10)
                .padding(10, 8)
                .gap(8)
                .align(Align::Center)
                .show(|ui| {
                    ui.icon(Icon::CircleDashed).size(16).color(AMBER_600);
                    ui.text(msg).font(Font::Small).color(secondary);
                });
            }
        }
    });

    if let Some(unit) = quick_target {
        state.target_unit = Some(unit);
        recompute(state, en);
    }

    ui.hints(&[
        ("Toolbox", tr(en, "Formules / Unites", "Formulas / Units")),
             ("Back", tr(en, "Quitter", "Exit")),
    ]);

    render_modal(ui, state, en);
}

fn section_card(ui: &mut Ui, title: &str, badge_color: u16, content: impl FnOnce(&mut Ui)) {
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

fn render_modal(ui: &mut Ui, state: &mut State, en: bool) {
    let Modal::Toolbox { tab } = state.modal else {
        return;
    };

    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let secondary = ui.theme.secondary;
    let mut close = false;
    let mut clear_all = false;
    let mut clear_target = false;
    let mut next_tab: Option<ToolboxTab> = None;
    let mut picked_insert: Option<&'static str> = None;
    let mut picked_target: Option<&'static str> = None;
    let mut picked_preset: Option<&FormulaPreset> = None;

    ui.overlay(Align::Center)
    .width(292)
    .background(surface)
    .radius(14)
    .padding(10, 8)
    .gap(6)
    .show(|ui| {
        ui.theme.surface = track;

        ui.row().gap(4).show(|ui| {
            ui.button(tr(en, "Formules", "Formulas")).on_click(|| {
                next_tab = Some(ToolboxTab::Formulas);
            });
            ui.button("-> Conv").on_click(|| {
                next_tab = Some(ToolboxTab::ConvertTo);
            });
            ui.button(tr(en, "Unites", "Units")).on_click(|| {
                next_tab = Some(ToolboxTab::Units);
            });
            ui.button(tr(en, "Effacer", "Clear")).on_click(|| {
                clear_all = true;
            });
        });

        ui.column().height(155).scroll().gap(4).show(|ui| match tab {
            ToolboxTab::Formulas => {
                ui.text(tr(
                    en,
                    "Physique & Chimie (cliquez pour charger)",
                           "Physics & Chemistry (tap to load)",
                ))
                .font(Font::SmallStrong)
                .color(secondary);

                for f in FORMULAS {
                    let label = if en { f.title_en } else { f.title_fr };
                    ui.list_row(Icon::ChevronRight, label, f.formula_hint)
                    .on_click(|| picked_preset = Some(f));
                }
            }
            ToolboxTab::ConvertTo => {
                ui.text(tr(
                    en,
                    "Convertir le resultat vers :",
                    "Convert result to:",
                ))
                .font(Font::SmallStrong)
                .color(secondary);

                if state.target_unit.is_some() {
                    ui.list_row(
                        Icon::CircleDashed,
                        tr(en, "Retirer la conversion cible", "Remove target conversion"),
                                "",
                    )
                    .on_click(|| clear_target = true);
                }

                for &unit in TARGET_UNITS {
                    let label = format!("-> {}", unit);
                    ui.list_row(Icon::ChevronRight, &label, "")
                    .on_click(|| picked_target = Some(unit));
                }
            }
            ToolboxTab::Units => {
                for &(group_fr, group_en, units) in UNIT_GROUPS {
                    ui.text(if en { group_en } else { group_fr })
                    .font(Font::SmallStrong)
                    .color(AMBER_600);
                    for &u in units {
                        ui.button(u).on_click(|| picked_insert = Some(u));
                    }
                }
            }
        });

        close = ui.take(Key::Back) || ui.take(Key::Toolbox);
    });
    ui.theme.surface = surface;

    if let Some(new_tab) = next_tab {
        state.modal = Modal::Toolbox { tab: new_tab };
        ui.set_focus(0);
    } else if clear_all {
        state.expr.clear();
        state.target_unit = None;
        recompute(state, en);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if clear_target {
        state.target_unit = None;
        recompute(state, en);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if let Some(preset) = picked_preset {
        state.expr = String::from(preset.expr);
        state.target_unit = preset.target.map(String::from);
        recompute(state, en);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if let Some(unit) = picked_target {
        state.target_unit = Some(String::from(unit));
        recompute(state, en);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if let Some(tok) = picked_insert {
        state.expr.push_str(tok);
        recompute(state, en);
        state.modal = Modal::None;
        ui.set_focus(0);
    } else if close {
        state.modal = Modal::None;
        ui.set_focus(0);
    }
}

fn translate_error<'a>(en: bool, err: &'a str) -> &'a str {
    if !en {
        return err;
    }
    match err {
        "Expression vide" => "Empty expression",
        "Unite invalide" => "Invalid unit",
        "Unite inconnue" => "Unknown unit",
        "Temperature non composable" => "Temperature cannot be compounded",
        "Nombre invalide" => "Invalid number",
        "Caractere inconnu" => "Unknown character",
        "Dimensions incompatibles (+)" => "Incompatible dimensions (+)",
        "Dimensions incompatibles (-)" => "Incompatible dimensions (-)",
        "Division par zero" => "Division by zero",
        "Parenthese non fermee" => "Unclosed parenthesis",
        "Expression invalide" => "Invalid expression",
        "Syntaxe inattendue" => "Unexpected syntax",
        "Unite cible incompatible" => "Incompatible target unit",
        _ => "Invalid expression",
    }
}
