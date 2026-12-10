// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

mod chemistry;
mod data;
mod strings;

use core::fmt::{self, Write};
use data::{ELEMENTS, Element, Family, unpack};
use graphite_ui::{Align, CellGrid, Font, GridCell, Icon, Shape, Ui, color::*};
use librecalc_abi::Key;

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::CircleDashed, SKY_500),
    EXAM
);

struct StackBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StackBuf<N> {
    const fn new() -> Self {
        Self {
            buf: [0; N],
            len: 0,
        }
    }

    fn as_str(&self) -> &str {
        core::str::from_utf8(&self.buf[..self.len]).unwrap_or("")
    }
}

impl<const N: usize> Write for StackBuf<N> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let bytes = s.as_bytes();
        let avail = N.saturating_sub(self.len);
        let n = bytes.len().min(avail);
        self.buf[self.len..self.len + n].copy_from_slice(&bytes[..n]);
        self.len += n;
        Ok(())
    }
}

struct State {
    selected: usize,
    details: bool,
}

const fn family_color(family: Family) -> u16 {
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

const TABLE_CELL_WIDTH: i16 = 16;
const TABLE_CELL_HEIGHT: i16 = 18;
const TABLE_CELL_GAP: i16 = 1;
const TABLE_WIDTH: i16 = 18 * TABLE_CELL_WIDTH + 17 * TABLE_CELL_GAP;
const TABLE_HEIGHT: i16 = 9 * TABLE_CELL_HEIGHT + 8 * TABLE_CELL_GAP;
const EMPTY_CELL: GridCell = GridCell {
    row: 0,
    column: 0,
    background: 0,
    text: NEUTRAL_400,
    label: [0; 4],
    filled: false,
};

const fn table_cells() -> [GridCell; ELEMENTS.len() + 2] {
    let mut cells = [EMPTY_CELL; ELEMENTS.len() + 2];
    let mut index = 0;
    while index < ELEMENTS.len() {
        let element = ELEMENTS[index];
        cells[index] = GridCell {
            row: element.row,
            column: element.col,
            background: family_color(element.family),
            text: WHITE,
            label: element.symbol,
            filled: true,
        };
        index += 1;
    }
    cells[ELEMENTS.len()] = GridCell {
        row: 5,
        column: 2,
        label: [b'*', 0, 0, 0],
        ..EMPTY_CELL
    };
    cells[ELEMENTS.len() + 1] = GridCell {
        row: 6,
        column: 2,
        label: [b'*', 0, 0, 0],
        ..EMPTY_CELL
    };
    cells
}

static TABLE_CELLS: [GridCell; ELEMENTS.len() + 2] = table_cells();
static TABLE_GRID: CellGrid = CellGrid {
    cells: &TABLE_CELLS,
    cell_width: TABLE_CELL_WIDTH,
    cell_height: TABLE_CELL_HEIGHT,
    gap: TABLE_CELL_GAP,
    radius: 2,
    font: Font::Small,
    selected_background: WHITE,
    selected_text: BLACK,
};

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
    if ui.pressed(Key::Back) && !state.details {
        let _ = librecalc_abi::exit(0);
    }

    if state.details {
        if ui.pressed(Key::Back) {
            state.details = false;
            ui.transition(false);
            return;
        }
        if ui.pressed(Key::Left) {
            state.selected = if state.selected == 0 {
                ELEMENTS.len() - 1
            } else {
                state.selected - 1
            };
        } else if ui.pressed(Key::Right) {
            state.selected = (state.selected + 1) % ELEMENTS.len();
        }
        render_details(ui, &ELEMENTS[state.selected]);
    } else {
        if ui.pressed(Key::Back) {
            ui.exit(0);
            return;
        }
        if ui.pressed(Key::Left) {
            state.selected = move_selection(state.selected, 0, -1);
        } else if ui.pressed(Key::Right) {
            state.selected = move_selection(state.selected, 0, 1);
        } else if ui.pressed(Key::Up) {
            state.selected = move_selection(state.selected, -1, 0);
        } else if ui.pressed(Key::Down) {
            state.selected = move_selection(state.selected, 1, 0);
        } else if ui.pressed(Key::OK) || ui.pressed(Key::EXE) {
            state.details = true;
            ui.transition(true);
            return;
        }
        render_table(ui, state);
    }
}

fn render_table(ui: &mut Ui, state: &mut State) {
    let s = strings::get();
    let el = &ELEMENTS[state.selected];
    let mut header = StackBuf::<64>::new();
    let _ = write!(
        header,
        "Z={} {} ({}) - {} g/mol",
        el.z,
        s.name(el),
        unpack(&el.symbol),
        unpack(&el.molar_mass)
    );
    ui.status_bar(header.as_str());

    ui.column().grow(1).padding(4, 2).gap(1).show(|ui| {
        // The records and the compact cell list both stay in external Flash.
        // Graphite emits one command for the whole grid instead of allocating
        // and duplicating hundreds of widgets or drawing commands in RAM.
        ui.shape(
            TABLE_WIDTH,
            TABLE_HEIGHT,
            Shape::CellGrid(&TABLE_GRID, state.selected),
        );

        ui.row()
            .padding(2, 1)
            .gap(6)
            .align(Align::Center)
            .show(|ui| {
                ui.text(s.family(el.family)).color(SKY_400).font(Font::Small);
                ui.spacer();
                ui.text(s.table_hint)
                    .color(NEUTRAL_400)
                    .font(Font::Small);
            });
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    let (surface, secondary) = (ui.theme.surface, ui.theme.secondary);
    ui.row()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .gap(10)
        .align(Align::Center)
        .show(|ui| {
            ui.text(label);
            ui.spacer();
            ui.text(value).color(secondary);
        });
}

fn render_details(ui: &mut Ui, el: &Element) {
    let s = strings::get();
    let mut title = StackBuf::<64>::new();
    let _ = write!(
        title,
        "{} ({}) - Z={}",
        s.name(el),
        unpack(&el.symbol),
        el.z
    );
    ui.status_bar(title.as_str());

    let mut buf = StackBuf::<48>::new();

    ui.column()
        .scroll()
        .grow(1)
        .padding(8, 4)
        .gap(4)
        .show(|ui| {
            buf.len = 0;
            let _ = write!(buf, "{}", el.z);
            info_row(ui, s.atomic_number, buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{}", el.a);
            info_row(ui, s.mass_number, buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{} g.mol⁻¹", unpack(&el.molar_mass));
            info_row(ui, s.molar_mass, buf.as_str());

            info_row(ui, s.configuration, unpack(&el.config));
            info_row(ui, s.electronegativity, unpack(&el.electronegativity));
            info_row(ui, s.family, s.family(el.family));
            info_row(ui, s.radius, unpack(&el.radius));
            info_row(ui, s.state, s.state(el.state));
            info_row(ui, s.melting, unpack(&el.t_fus));
            info_row(ui, s.boiling, unpack(&el.t_ebu));

            buf.len = 0;
            let _ = write!(buf, "{} g.cm⁻³", unpack(&el.density));
            info_row(ui, s.density, buf.as_str());

            buf.len = 0;
            let _ = write!(buf, "{} J.mol⁻¹", unpack(&el.e_ea));
            info_row(ui, s.electron_affinity, buf.as_str());

            info_row(ui, s.ionisation, unpack(&el.e_i));

            ui.divider();
            ui.column().padding(4, 4).show(|ui| {
                ui.text(s.conditions)
                    .color(NEUTRAL_400)
                    .font(Font::Small);
                ui.text(s.conditions_note)
                    .color(NEUTRAL_400)
                    .font(Font::Small);
            });
        });
}
