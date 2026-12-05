// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod chem;
mod chemistry;
mod elements;
mod strings;

use alloc::{format, string::String, vec::Vec};
use chem::{AnalysisResult, analyze_equation};
use elements::{ELEMENTS, matches_query};
use graphite_ui::{Align, Font, Icon, Ui, color::*};
use librecalc_abi::Key;

librecalc_abi::app!(strings::APP_NAMES, main, graphite_ui::app_icon(Icon::Sigma, SKY_500));

const FREQUENT_ITEMS: [&str; 24] = [
    "-> ",
"O2",
"CO2",
"H2O",
"CH4",
"C3H8",
"H+",
"HO-",
"HCl",
"NH3",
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
"(",
")",
];

enum Modal {
    None,
    Frequent,
    Elements {
        query: String,
    },
    AtomConfig {
        symbol: &'static str,
        count: u8,
        delta_e: i8,
    },
}

struct State {
    equation: String,
    cursor: usize,
    result: Result<AnalysisResult, &'static str>,
    modal: Modal,
}

fn is_french(s: &strings::Strings) -> bool {
    s.none == "Aucune"
}

fn tr<'a>(fr_lang: bool, fr: &'a str, en: &'a str) -> &'a str {
    if fr_lang { fr } else { en }
}

fn main() -> u32 {
    let initial = String::from("C3H8 + O2 -> CO2 + H2O");
    let len = initial.len();
    let mut state = State {
        result: analyze_equation(&initial),
        equation: initial,
        cursor: len,
        modal: Modal::None,
    };
    graphite_ui::run(|ui| render_app(ui, &mut state))
}

fn render_app(ui: &mut Ui, state: &mut State) {
    if matches!(state.modal, Modal::None) && ui.pressed(Key::Back) {
        ui.exit(0);
    }

    if matches!(state.modal, Modal::None) && ui.take(Key::Toolbox) {
        state.modal = Modal::Frequent;
        ui.set_focus(0);
    }

    // Raccourcis clavier directs et déplacement du curseur
    if matches!(state.modal, Modal::None) {
        if ui.take(Key::Left) {
            if state.cursor > 0 {
                state.cursor -= 1;
            }
        } else if ui.take(Key::Right) {
            if state.cursor < state.equation.len() {
                state.cursor += 1;
            }
        } else if ui.take(Key::Backspace) {
            if state.cursor > 0 {
                state.cursor -= 1;
                state.equation.remove(state.cursor);
                state.result = analyze_equation(&state.equation);
            }
        } else if ui.take(Key::Plus) {
            state.equation.insert(state.cursor, '+');
            state.cursor += 1;
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Minus) {
            state.equation.insert(state.cursor, '-');
            state.cursor += 1;
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Power) {
            state.equation.insert(state.cursor, '^');
            state.cursor += 1;
            state.result = analyze_equation(&state.equation);
        } else if ui.take(Key::Pi) {
            state.equation.insert(state.cursor, '=');
            state.cursor += 1;
            state.result = analyze_equation(&state.equation);
        }
    }

    let s = strings::get();
    let fr = is_french(s);
    let accent = ui.theme.accent;
    let secondary = ui.theme.secondary;
    let surface = ui.theme.surface;

    ui.status_bar(s.app_name);

    ui.column()
    .scroll()
    .grow(1)
    .padding(10, 4)
    .gap(8)
    .show(|ui| {
        // 1. Champ de saisie natif avec curseur visuel '|'
        let mut display_eq = state.equation.clone();
        let pos = state.cursor.min(display_eq.len());
        display_eq.insert(pos, '|');

        ui.text_field(s.input_placeholder, &display_eq)
        .on_change(|next| {
            let cleaned: String = next.chars().filter(|&c| c != '|').collect();
            if cleaned.len() > state.equation.len() {
                let added = &cleaned[state.equation.len()..];
                let insert_pos = state.cursor.min(state.equation.len());
                let formatted = smart_chem_format_at(&state.equation, insert_pos, added);
                state.equation.insert_str(insert_pos, &formatted);
                state.cursor = insert_pos + formatted.len();
            } else if cleaned.len() < state.equation.len() {
                if state.cursor > 0 {
                    state.cursor -= 1;
                    state.equation.remove(state.cursor);
                }
            } else {
                state.equation = cleaned;
            }
            state.result = analyze_equation(&state.equation);
        });

        // 2. Bouton rapide Toolbox
        ui.list_row(Icon::Pencil, s.insert, "Toolbox")
        .on_click(|| {
            state.modal = Modal::Frequent;
            ui.set_focus(0);
        });

        // 3. Affichage des resultats
        match &state.result {
            Ok(res) => {
                if let Some(balanced) = &res.balanced_equation {
                    section_card(
                        ui,
                        tr(fr, "Equation equilibree", "Balanced equation"),
                                 VIOLET_500,
                                 |ui| {
                                     ui.text(balanced).font(Font::BodyStrong);
                                 },
                    );
                }

                if !res.pairs.is_empty() {
                    section_card(ui, s.pairs, accent, |ui| {
                        for p in &res.pairs {
                            ui.row().gap(6).align(Align::Center).show(|ui| {
                                ui.text(&p.ox).font(Font::BodyStrong).color(accent);
                                ui.text("/").color(secondary);
                                ui.text(&p.red).font(Font::BodyStrong);
                            });
                        }
                    });

                    section_card(ui, s.half_equations, EMERALD_600, |ui| {
                        for p in &res.pairs {
                            ui.text(&p.equation).font(Font::SmallStrong);
                        }
                    });
                }

                section_card(ui, s.spectators, AMBER_600, |ui| {
                    if res.spectators.is_empty() {
                        ui.text(s.none).font(Font::Small).color(secondary);
                    } else {
                        let joined = res.spectators.join(", ");
                        ui.text(&joined).font(Font::BodyStrong);
                    }
                });
            }
            Err(err) => {
                ui.row()
                .focusable()
                .background(surface)
                .radius(10)
                .padding(10, 8)
                .gap(8)
                .align(Align::Center)
                .show(|ui| {
                    ui.icon(Icon::CircleDashed).size(16).color(AMBER_600);
                    ui.text(err).font(Font::Small).color(secondary);
                });
            }
        }
    });

    ui.hints(&[("Toolbox", s.hint_toolbox), ("Back", s.hint_back)]);

    render_modals(ui, state);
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

fn render_modals(ui: &mut Ui, state: &mut State) {
    let s = strings::get();
    let fr = is_french(s);
    let surface = ui.theme.surface;
    let track = ui.theme.track;
    let secondary = ui.theme.secondary;
    let accent = ui.theme.accent;

    match &mut state.modal {
        Modal::None => {}

        Modal::Frequent => {
            let mut close = false;
            let mut open_elements = false;
            let mut clear_all = false;
            let mut picked_token: Option<&'static str> = None;

            ui.overlay(Align::Center)
            .width(280)
            .background(surface)
            .radius(14)
            .padding(12, 10)
            .gap(6)
            .show(|ui| {
                ui.theme.surface = track;
                ui.text(s.toolbox_title).font(Font::TitleStrong);

                ui.column().height(155).scroll().gap(4).show(|ui| {
                    ui.list_row(Icon::Folder, s.all_elements, "")
                    .on_click(|| open_elements = true);

                    ui.list_row(
                        Icon::CircleDashed,
                        tr(fr, "Effacer l'equation", "Clear equation"),
                                "",
                    )
                    .on_click(|| clear_all = true);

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
            } else if clear_all {
                state.equation.clear();
                state.cursor = 0;
                state.result = analyze_equation(&state.equation);
                state.modal = Modal::None;
                ui.set_focus(0);
            } else if let Some(tok) = picked_token {
                insert_token_at(&mut state.equation, &mut state.cursor, tok, false);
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
                ui.text(s.elements_title).font(Font::TitleStrong);

                ui.text_field(s.search, query).on_change(|q| *query = q);

                let filtered: Vec<_> = ELEMENTS
                .iter()
                .filter(|el| matches_query(el, query))
                .collect();

                ui.column().height(115).scroll().gap(4).show(|ui| {
                    for el in filtered.iter().take(25) {
                        let label = format!("{} - {}", el.symbol, el.name());
                        let z_str = format!("Z={}", el.z);
                        ui.list_row(Icon::ChevronRight, &label, &z_str)
                        .on_click(|| chosen_symbol = Some(el.symbol));
                    }
                });

                back_to_freq = ui.take(Key::Back);
            });
            ui.theme.surface = surface;

            if let Some(sym) = chosen_symbol {
                state.modal = Modal::AtomConfig {
                    symbol: sym,
                    count: 1,
                    delta_e: 0,
                };
                ui.set_focus(0);
            } else if back_to_freq {
                state.modal = Modal::Frequent;
                ui.set_focus(0);
            }
        }

        Modal::AtomConfig {
            symbol,
            count,
            delta_e,
        } => {
            let sym = *symbol;
            let mut back_to_elements = false;
            let mut insert_mode: Option<bool> = None;

            ui.overlay(Align::Center)
            .width(280)
            .background(surface)
            .radius(14)
            .padding(12, 10)
            .gap(6)
            .show(|ui| {
                ui.theme.surface = track;
                ui.text(tr(fr, "Indice & Charge", "Subscript & Charge"))
                .font(Font::TitleStrong);

                let preview = format_species_part(sym, *count, *delta_e);
                ui.row().align(Align::Center).show(|ui| {
                    ui.spacer();
                    ui.text(&preview).font(Font::TitleStrong).color(accent);
                    ui.spacer();
                });

                let count_idx = (*count).saturating_sub(1) as i16;
                ui.slider(tr(fr, "Indice (atomes)", "Subscript (atoms)"), count_idx, 12)
                .on_change(|v| *count = (v + 1) as u8);

                let charge_idx = (*delta_e + 4) as i16;
                ui.slider(s.electrons, charge_idx, 11)
                .on_change(|v| *delta_e = (v - 4) as i8);

                ui.text(tr(
                    fr,
                    "Coller pour former C3H8, CO2...",
                    "Append to build C3H8, CO2...",
                ))
                .font(Font::Small)
                .color(secondary);

                ui.button(tr(fr, "Coller a la molecule", "Append to molecule"))
                .on_click(|| insert_mode = Some(true));

                ui.button(s.insert_equation)
                .on_click(|| insert_mode = Some(false));

                back_to_elements = ui.take(Key::Back);
            });
            ui.theme.surface = surface;

            if let Some(glue) = insert_mode {
                let token = format_species_part(sym, *count, *delta_e);
                insert_token_at(&mut state.equation, &mut state.cursor, &token, glue);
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

fn smart_chem_format_at(equation: &str, pos: usize, added: &str) -> String {
    let mut out = String::with_capacity(added.len());
    let mut prev = if pos > 0 {
        equation.as_bytes()[pos - 1]
    } else {
        b' '
    };

    for ch in added.chars() {
        let capitalize = ch.is_ascii_lowercase()
        && (prev == b' '
        || prev == b'+'
        || prev == b'('
        || prev == b'>'
        || prev == b'='
        || prev.is_ascii_digit());
        let final_ch = if capitalize {
            ch.to_ascii_uppercase()
        } else {
            ch
        };
        out.push(final_ch);
        prev = final_ch as u8;
    }
    out
}

fn format_species_part(symbol: &str, count: u8, delta_e: i8) -> String {
    let mut out = String::from(symbol);
    if count > 1 {
        out.push_str(&format!("{}", count));
    }
    let needs_caret = count > 1 || !symbol.bytes().any(|b| b.is_ascii_lowercase());
    match delta_e {
        0 => {}
        1 => out.push('+'),
        -1 => out.push('-'),
        n if n > 1 => {
            if needs_caret {
                out.push_str(&format!("^{}+", n));
            } else {
                out.push_str(&format!("{}+", n));
            }
        }
        n => {
            if needs_caret {
                out.push_str(&format!("^{}-", -n));
            } else {
                out.push_str(&format!("{}-", -n));
            }
        }
    }
    out
}

fn insert_token_at(input: &mut String, cursor: &mut usize, token: &str, glue: bool) {
    let mut pos = (*cursor).min(input.len());
    if token == "(" || token == ")" || glue {
        input.insert_str(pos, token);
        *cursor = pos + token.len();
        return;
    }

    let before = input[..pos].trim_end();
    let prefix = if !before.is_empty()
    && !before.ends_with('+')
    && !before.ends_with('>')
    && !before.ends_with('=')
    && !before.ends_with('(')
    {
        " + "
    } else if pos > 0 && !input[..pos].ends_with(' ') && !input[..pos].ends_with('(') {
        " "
    } else {
        ""
    };

    input.insert_str(pos, prefix);
    pos += prefix.len();
    input.insert_str(pos, token);
    *cursor = pos + token.len();
}
