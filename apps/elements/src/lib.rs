// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod data;

use alloc::format;
use data::{ELEMENTS, Element, Family};
use graphite_ui::{Align, Icon, Ui, color::*};
use librecalc_abi::Key;

librecalc_abi::app!("Elements", main, graphite_ui::app_icon(Icon::CircleDashed, SKY_500));

struct State {
    selected: usize, // index dans ELEMENTS (0..118)
    details: bool,
}

fn family_color(family: Family) -> u16 {
    match family {
        Family::NonMetal => EMERALD_600,
        Family::NobleGas => VIOLET_500,
        Family::AlkaliMetal => ROSE_500,
        Family::AlkalineEarth => AMBER_600,
        Family::Metalloid => SKY_500,
        Family::Halogen => BLUE_500,
        Family::PostTransition => SKY_800,
        Family::TransitionMetal => NEUTRAL_600,
        Family::Lanthanide => SKY_400,
        Family::Actinide => NEUTRAL_500,
    }
}

fn find_by_pos(row: u8, col: u8) -> Option<usize> {
    ELEMENTS
    .iter()
    .position(|el| el.row == row && el.col == col)
}

fn move_selection(selected: usize, d_row: i8, d_col: i8) -> usize {
    let cur = &ELEMENTS[selected];
    let mut r = cur.row as i8;
    let mut c = cur.col as i8;

    if d_col != 0 {
        for _ in 0..18 {
            c = (c + d_col).rem_euclid(18);
            if let Some(idx) = find_by_pos(r as u8, c as u8) {
                return idx;
            }
        }
    }

    if d_row != 0 {
        for _ in 0..9 {
            r = (r + d_row).rem_euclid(9);
            if let Some(idx) = find_by_pos(r as u8, c as u8) {
                return idx;
            }
            // Si la colonne exacte est vide sur cette ligne, cherche la case la plus proche
            for offset in 1..18 {
                if c - offset >= 0 {
                    if let Some(idx) = find_by_pos(r as u8, (c - offset) as u8) {
                        return idx;
                    }
                }
                if c + offset < 18 {
                    if let Some(idx) = find_by_pos(r as u8, (c + offset) as u8) {
                        return idx;
                    }
                }
            }
        }
    }

    selected
}

fn main() -> u32 {
    let mut state = State {
        selected: 0,
        details: false,
    };
    graphite_ui::run(|ui| render(ui, &mut state))
}

fn render(ui: &mut Ui, state: &mut State) {
    if state.details {
        if ui.take(Key::Back) {
            state.details = false;
            return;
        }
        if ui.take(Key::Left) {
            state.selected = if state.selected == 0 {
                ELEMENTS.len() - 1
            } else {
                state.selected - 1
            };
        } else if ui.take(Key::Right) {
            state.selected = (state.selected + 1) % ELEMENTS.len();
        }
        render_details(ui, &ELEMENTS[state.selected]);
    } else {
        if ui.take(Key::Back) {
            ui.exit(0);
            return;
        }
        if ui.take(Key::Left) {
            state.selected = move_selection(state.selected, 0, -1);
        } else if ui.take(Key::Right) {
            state.selected = move_selection(state.selected, 0, 1);
        } else if ui.take(Key::Up) {
            state.selected = move_selection(state.selected, -1, 0);
        } else if ui.take(Key::Down) {
            state.selected = move_selection(state.selected, 1, 0);
        } else if ui.take(Key::OK) || ui.take(Key::EXE) {
            state.details = true;
            return;
        }
        render_table(ui, state);
    }
}

fn render_table(ui: &mut Ui, state: &mut State) {
    let el = &ELEMENTS[state.selected];
    let header = format!(
        "Z={} {} ({}) - {} g/mol",
                         el.z, el.name, el.symbol, el.molar_mass
    );
    ui.status_bar(&header);

    ui.column().grow(1).padding(4, 2).gap(2).show(|ui| {
        ui.grid(18).gap(1).show(|ui| {
            for r in 0..9u8 {
                for c in 0..18u8 {
                    if let Some(idx) = find_by_pos(r, c) {
                        let item = &ELEMENTS[idx];
                        let is_sel = idx == state.selected;
                        let bg = if is_sel {
                            WHITE
                        } else {
                            family_color(item.family)
                        };
                        let fg = if is_sel { BLACK } else { WHITE };
                        ui.column()
                        .width(16)
                        .height(18)
                        .background(bg)
                        .radius(2)
                        .align(Align::Center)
                        .show(|ui| {
                            ui.text(item.symbol).color(fg).size(10);
                        });
                    } else {
                        let placeholder = if (r == 5 || r == 6) && c == 2 {
                            "*"
                        } else {
                            ""
                        };
                        ui.column()
                        .width(16)
                        .height(18)
                        .align(Align::Center)
                        .show(|ui| {
                            if !placeholder.is_empty() {
                                ui.text(placeholder).color(NEUTRAL_400).size(10);
                            }
                        });
                    }
                }
            }
        });

        ui.row().padding(2, 1).gap(6).align(Align::Center).show(|ui| {
            ui.text(el.family.label()).color(SKY_400).size(11);
            ui.spacer();
            ui.text("OK: Fiche  Fleches: Naviguer")
            .color(NEUTRAL_400)
            .size(10);
        });
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.row()
    .padding(6, 3)
    .background(NEUTRAL_800)
    .radius(4)
    .align(Align::Center)
    .show(|ui| {
        ui.text(label).color(SKY_300).size(12);
        ui.spacer();
        ui.text(value).color(WHITE).size(12);
    });
}

fn render_details(ui: &mut Ui, el: &Element) {
    let title = format!("{} ({}) - Z={}", el.name, el.symbol, el.z);
    ui.status_bar(&title);

    ui.column().scroll().grow(1).padding(8, 4).gap(4).show(|ui| {
        info_row(ui, "Z (Numero atomique)", &format!("{}", el.z));
        info_row(ui, "A (Nombre de masse)", &format!("{}", el.a));
        info_row(ui, "M (Masse molaire)", &format!("{} g.mol⁻¹", el.molar_mass));
        info_row(ui, "CE (Config. electronique)", el.config);
        info_row(ui, "χ (Electronegativite)", el.electronegativity);
        info_row(ui, "Groupe", el.family.label());
        info_row(ui, "r (Rayon atomique)", el.radius);
        info_row(ui, "Etat", el.state);
        info_row(ui, "Tfus (Fusion)", el.t_fus);
        info_row(ui, "Tebu (Ebullition)", el.t_ebu);
        info_row(ui, "ρ (Masse volumique)", &format!("{} g.cm⁻³", el.density));
        info_row(ui, "Eea (Affinite elect.)", &format!("{} J.mol⁻¹", el.e_ea));
        info_row(ui, "Ei (Ionisation)", el.e_i);

        ui.divider();
        ui.column().padding(4, 4).show(|ui| {
            ui.text("Valeurs donnees pour T = 0 °C et P = 1 atm")
            .color(NEUTRAL_400)
            .size(10);
            ui.text("(masse volumique et pression pour temperature ambiante).")
            .color(NEUTRAL_400)
            .size(10);
        });
    });
}
