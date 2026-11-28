// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::boxed::Box;
use alloc::string::{String as AllocString, ToString};
use alloc::vec::Vec as AllocVec;
use core::fmt::Write;
use graphite_ui::{Align, Icon, Ui, color::*};
use heapless::String;
use librecalc_abi::Key;

librecalc_abi::app!(
    "Calcul",
    main,
    graphite_ui::app_icon(Icon::Calculator, AMBER_600)
);

const MAX_EXPR: usize = 120;
const MAX_HISTORY: usize = 10;

struct CalcEntry {
    expr: AllocString,
    result: AllocString,
}

struct SimpleCalcApp {
    input: String<MAX_EXPR>,
    cursor: usize,
    history: AllocVec<CalcEntry>,
    prev_keys: u64,
}

impl SimpleCalcApp {
    fn new() -> Self {
        Self {
            input: String::new(),
            cursor: 0,
            history: AllocVec::new(),
            // Initialise prev_keys avec l'état actuel du clavier pour ignorer
            // toute touche (OK/EXE) encore maintenue au lancement de l'app.
            prev_keys: librecalc_abi::keyboard_scan().unwrap_or(0),
        }
    }

    fn insert(&mut self, text: &str) {
        if self.input.len() + text.len() > MAX_EXPR {
            return;
        }
        let mut next = String::<MAX_EXPR>::new();
        let _ = next.push_str(&self.input[..self.cursor]);
        let _ = next.push_str(text);
        let _ = next.push_str(&self.input[self.cursor..]);
        self.input = next;
        self.cursor += text.len();
    }

    fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let prev = self.input[..self.cursor]
        .char_indices()
        .last()
        .map(|(idx, _)| idx)
        .unwrap_or(0);
        let mut next = String::<MAX_EXPR>::new();
        let _ = next.push_str(&self.input[..prev]);
        let _ = next.push_str(&self.input[self.cursor..]);
        self.input = next;
        self.cursor = prev;
    }

    fn execute(&mut self) {
        let trimmed = self.input.trim();
        if trimmed.is_empty() {
            return;
        }
        if self.history.len() >= MAX_HISTORY {
            self.history.remove(0);
        }
        self.history.push(CalcEntry {
            expr: trimmed.to_string(),
                          result: "Erreur : moteur math déconnecté (test UI)".to_string(),
        });
        self.input.clear();
        self.cursor = 0;
    }

    fn handle_keys(&mut self) {
        let keys = librecalc_abi::keyboard_scan().unwrap_or(0);
        let pressed = keys & !self.prev_keys;
        self.prev_keys = keys;

        if pressed == 0 {
            return;
        }

        let mods = librecalc_abi::modifiers().unwrap_or(0);
        let shift = (mods & 1) != 0;
        let alpha = (mods & 6) != 0;
        let hit = |k: Key| (pressed & (1u64 << (k as u8))) != 0;

        if hit(Key::Back) {
            if !self.input.is_empty() {
                self.input.clear();
                self.cursor = 0;
            } else {
                let _ = librecalc_abi::exit(0);
            }
            return;
        }

        if hit(Key::Left) && self.cursor > 0 {
            self.cursor = self.input[..self.cursor]
            .char_indices()
            .last()
            .map(|(idx, _)| idx)
            .unwrap_or(0);
            return;
        }

        if hit(Key::Right) && self.cursor < self.input.len() {
            if let Some(ch) = self.input[self.cursor..].chars().next() {
                self.cursor += ch.len_utf8();
            }
            return;
        }

        if hit(Key::Backspace) {
            self.backspace();
            return;
        }

        if hit(Key::OK) || hit(Key::EXE) {
            self.execute();
            return;
        }

        if !alpha && hit(Key::XNT) {
            self.insert("x");
            return;
        }

        for bit in 0..64u8 {
            if (pressed & (1u64 << bit)) != 0 {
                if let Some(ch) = graphite_ui::character(bit, shift, alpha) {
                    let mut buf = [0u8; 4];
                    self.insert(ch.encode_utf8(&mut buf));
                }
            }
        }
    }
}

fn main() -> u32 {
    let mut app = Box::new(SimpleCalcApp::new());
    graphite_ui::run(|ui| render(ui, &mut app))
}

fn render(ui: &mut Ui, app: &mut SimpleCalcApp) {
    app.handle_keys();

    ui.status_bar("Calcul (Test UI)");

    ui.column().grow(1).padding(6, 4).gap(4).show(|ui| {
        ui.column().scroll().grow(1).gap(4).show(|ui| {
            if app.history.is_empty() {
                ui.text("Tapez une expression puis appuyez sur OK / EXE.");
            }
            for item in &app.history {
                let mut line = String::<192>::new();
                let _ = write!(line, "{}  ->  {}", item.expr, item.result);
                ui.text(&line);
            }
        });

        ui.row().gap(4).align(Align::Center).show(|ui| {
            let mut prompt = String::<MAX_EXPR>::new();
            let _ = prompt.push_str(&app.input[..app.cursor]);
            let _ = prompt.push('|');
            let _ = prompt.push_str(&app.input[app.cursor..]);
            ui.text(&prompt);
        });
    });
}
