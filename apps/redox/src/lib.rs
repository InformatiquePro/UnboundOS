// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod chem;
mod elements;

use alloc::{format, string::String, vec::Vec};
use chem::{AnalysisResult, analyze_equation};
use elements::{ELEMENTS, matches_query};
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use librecalc_abi::{Key, setting};

librecalc_abi::app!("Redox", main, graphite_ui::app_icon(Icon::Sigma, SKY_500));

const FREQUENT_ITEMS: [&str; 16] = [
    "-> ",
"MnO4-",
"Mn2+",
"Fe2+",
"Fe3+",
"Cu2+",
"Cu",
"Cr2O7^2-",
"Cr3+",
"I2",
"I-",
"S2O3^2-",
"S4O6^2-",
"H+",
"H2O",
"HO-",
];

enum Modal {
    None,
    Frequent,
    Elements { query: String },
    Ion { symbol: &'static str, delta_e: i8 },
}

struct State {
    equation: String,
    result: Result<AnalysisResult, &'static str>,
    modal: Modal,
}

fn tr<'a>(en: bool, fr: &'a str, eng: &'a str) -> &'a str {
    if en { eng } else { fr }
}

fn main() -> u32 {
    let initial = String::from("MnO4- + Fe2+ -> Mn2+ + Fe3+");
    let mut state = State {
        result: analyze_equation(&initial),
        equation: initial,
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
        state.modal = Modal::Frequent;
        ui.set_focus(0);
    }

    if matches!(state.modal, Modal::None) {
        if ui.take(Key::Plus) {
            state.equation.push('+');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Minus) {
            state.equation.push('-');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Power) {
            state.equation.push('^');
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Pi) {
            state.equation.push('=');
            state.result = analyze_equation(&state.equation);
        }
    }

    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;

    ui.status_bar("Redox");

    ui.column()
    .scroll()
    .grow(1)
    .padding(10, 4)
    .gap(8)
    .show(|ui| {
        // 1. Champ de saisie natif
        ui.text_field("Ex: MnO4- + Fe2+ -> Mn2+ + Fe3+", &state.equation)
        .on_change(|next| {
            state.equation = smart_chem_format(&state.equation, next);
            state.result = analyze_equation(&state.equation);
        });

        // 2. Bouton rapide Toolbox
        ui.list_row(
            Icon::Pencil,
            tr(en, "Inserer espece / element", "Insert species / element"),
                    "Toolbox",
        )
        .on_click(|| {
            state.modal = Modal::Frequent;
            ui.set_focus(0);
        });

        // 3. Affichage des resultats (cartes focusables pour permettre le defilement)
        match &state.result {
            Ok(res) => {
                section_card(
                    ui,
                    tr(en, "Couples Ox / Red", "Redox pairs (Ox / Red)"),
                             accent,
                             |ui| {
                                 for p in &res.pairs {
                                     ui.row().gap(6).align(Align::Center).show(|ui| {
                                         ui.text(&p.ox).font(Font::BodyStrong).color(accent);
                                         ui.text("/").color(secondary);
                                         ui.text(&p.red).font(Font::BodyStrong);
                                     });
                                 }
                             },
                );

                section_card(
                    ui,
                    tr(en, "Demi-equations", "Half-equations"),
                             EMERALD_600,
                             |ui| {
                                 for p in &res.pairs {
                                     ui.text(&p.equation).font(Font::SmallStrong);
                                 }
                             },
                );

                section_card(
                    ui,
                    tr(en, "Especes spectatrices", "Spectator species"),
                             AMBER_600,
                             |ui| {
                                 if res.spectators.is_empty() {
                                     ui.text(tr(en, "Aucune", "None"))
                                     .font(Font::Small)
                                     .color(secondary);
                                 } else {
                                     let joined = res.spectators.join(", ");
                                     ui.text(&joined).font(Font::BodyStrong);
                                 }
                             },
                );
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

    ui.hints(&[
        ("Toolbox", tr(en, "Ions / Elements", "Ions / Elements")),
             ("Back", tr(en, "Quitter", "Exit")),
    ]);

    render_modals(ui, state, en);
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

fn translate_error<'a>(en: bool, err: &'a str) -> &'a str {
    if !en {
        return err;
    }
    match err {
        "Equation vide" => "Empty equation",
        "Utilisez -> ou = pour separer reactifs et produits" => {
            "Use -> or = to separate reactants and products"
        }
        "Reactifs ou produits manquants" => "Missing reactants or products",
        "Aucun couple redox identifie" => "No redox pair identified",
        "Demi-equation impossible a equilibrer" => "Unable to balance half-equation",
        _ => "Invalid equation",
    }
}

fn render_modals(ui: &mut Ui, state: &mut State, en: bool) {
    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let secondary = ui.theme.secondary;
    let accent = ui.theme.accent;

    match &mut state.modal {
        Modal::None => {}

        Modal::Frequent => {
            let mut close = false;
            let mut open_elements = false;
            let mut picked_token: Option<&'static str> = None;

            ui.overlay(Align::Center)
            .width(280)
            .background(surface)
            .radius(14)
            .padding(12, 10)
            .gap(6)
            .show(|ui| {
                ui.theme.surface = track;
                ui.text(tr(en, "Toolbox chimique", "Chemical Toolbox"))
                .font(Font::TitleStrong);

                ui.column().height(145).scroll().gap(4).show(|ui| {
                    ui.list_row(
                        Icon::Folder,
                        tr(en, "Tous les elements (118)", "All elements (118)"),
                                "",
                    )
                    .on_click(|| open_elements = true);

                    for &item in &FREQUENT_ITEMS {
                        ui.button(item).on_click(|| picked_token = Some(item));
                    }
                });

                close = ui.take(Key::Back) || ui.take(Key::Toolbox);
            });
            ui.theme.surface = surface;

            if open_elements {
                state.modal = Modal::Elements {
                    query: String::new(),
                };
                ui.set_focus(0);
            } else if let Some(tok) = picked_token {
                insert_token(&mut state.equation, tok);
                state.result = analyze_equation(&state.equation);
                state.modal = Modal::None;
                ui.set_focus(0);
            } else if close {
                state.modal = Modal::None;
                ui.set_focus(0);
            }
        }

        Modal::Elements { query } => {
            let mut back_to_freq = false;
            let mut chosen_symbol: Option<&'static str> = None;

            ui.overlay(Align::Center)
            .width(280)
            .background(surface)
            .radius(14)
            .padding(12, 10)
            .gap(6)
            .show(|ui| {
                ui.theme.surface = track;
                ui.text(tr(en, "Elements chimiques (118)", "Chemical elements (118)"))
                .font(Font::TitleStrong);

                ui.text_field(
                    tr(en, "Rechercher (ex: Cu, Fer...)", "Search (e.g. Cu, Iron...)"),
                              query,
                )
                .on_change(|q| *query = q);

                let filtered: Vec<_> = ELEMENTS
                .iter()
                .filter(|el| matches_query(el, query))
                .collect();

                ui.column().height(115).scroll().gap(4).show(|ui| {
                    for el in filtered.iter().take(25) {
                        let label = format!("{} - {}", el.symbol, el.name);
                        let z_str = format!("Z={}", el.z);
                        ui.list_row(Icon::ChevronRight, &label, &z_str)
                        .on_click(|| chosen_symbol = Some(el.symbol));
                    }
                });

                back_to_freq = ui.take(Key::Back);
            });
            ui.theme.surface = surface;

            if let Some(sym) = chosen_symbol {
                state.modal = Modal::Ion {
                    symbol: sym,
                    delta_e: 0,
                };
                ui.set_focus(0);
            } else if back_to_freq {
                state.modal = Modal::Frequent;
                ui.set_focus(0);
            }
        }

        Modal::Ion { symbol, delta_e } => {
            let sym = *symbol;
            let mut back_to_elements = false;
            let mut confirm = false;

            ui.overlay(Align::Center)
            .width(270)
            .background(surface)
            .radius(14)
            .padding(14, 12)
            .gap(8)
            .show(|ui| {
                ui.theme.surface = track;
                ui.text(tr(en, "Charge / Electrons echanges", "Charge / Exchanged electrons"))
                .font(Font::TitleStrong);

                let preview = format_ion(sym, *delta_e);
                ui.row().align(Align::Center).show(|ui| {
                    ui.spacer();
                    ui.text(&preview).font(Font::TitleStrong).color(accent);
                    ui.spacer();
                });

                let desc = match *delta_e {
                    0 => String::from(tr(en, "Atome neutre (direct)", "Neutral atom (direct)")),
                  n if n > 0 => {
                      if en {
                          format!("Loss of {} e- (cation)", n)
                      } else {
                          format!("Perte de {} e- (cation)", n)
                      }
                  }
                  n => {
                      if en {
                          format!("Gain of {} e- (anion)", -n)
                      } else {
                          format!("Gain de {} e- (anion)", -n)
                      }
                  }
                };
                ui.text(&desc).font(Font::Small).color(secondary);

                let slider_val = (*delta_e + 4) as i16;
                ui.slider(tr(en, "Electrons", "Electrons"), slider_val, 11)
                .on_change(|v| *delta_e = (v - 4) as i8);

                ui.button(tr(en, "Inserer dans l'equation", "Insert into equation"))
                .on_click(|| confirm = true);

                back_to_elements = ui.take(Key::Back);
            });
            ui.theme.surface = surface;

            if confirm {
                let token = format_ion(sym, *delta_e);
                insert_token(&mut state.equation, &token);
                state.result = analyze_equation(&state.equation);
                state.modal = Modal::None;
                ui.set_focus(0);
            } else if back_to_elements {
                state.modal = Modal::Elements {
                    query: String::new(),
                };
                ui.set_focus(0);
            }
        }
    }
}

fn smart_chem_format(old: &str, mut new: String) -> String {
    if new.len() == old.len() + 1 {
        if let Some(last) = new.pop() {
            let prev = new.as_bytes().last().copied().unwrap_or(b' ');
            let capitalize = last.is_ascii_lowercase()
            && (prev == b' '
            || prev == b'+'
            || prev == b'('
            || prev == b'>'
            || prev == b'='
            || prev.is_ascii_digit());
            new.push(if capitalize {
                last.to_ascii_uppercase()
            } else {
                last
            });
        }
    }
    new
}

fn format_ion(symbol: &str, delta_e: i8) -> String {
    match delta_e {
        0 => String::from(symbol),
        1 => format!("{}+", symbol),
        -1 => format!("{}-", symbol),
        n if n > 1 => format!("{}{}+", symbol, n),
        n => format!("{}{}-", symbol, -n),
    }
}

fn insert_token(input: &mut String, token: &str) {
    let trimmed = input.trim_end();
    if !trimmed.is_empty()
        && !trimmed.ends_with('+')
        && !trimmed.ends_with('>')
        && !trimmed.ends_with('=')
        {
            input.push_str(" + ");
        } else if !input.is_empty() && !input.ends_with(' ') {
            input.push(' ');
        }
        input.push_str(token);
}
