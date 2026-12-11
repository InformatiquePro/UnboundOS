// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use librecalc_abi::Key;

use crate::app::{CalculatorApp, Modal};
use crate::editor::Kind;

impl CalculatorApp {
    pub fn handle_keys(&mut self, ui: &mut Ui) {
        if self.modal != Modal::None {
            return;
        }
        let shift = ui.held(Key::ShiftOn);
        let alpha = ui.held(Key::AlphaOn) || ui.held(Key::AlphaLock);
        if self.handle_navigation(ui, shift) {
            return;
        }
        if ui.take(Key::EXE) || ui.take(Key::OK) {
            self.confirm_selection();
            return;
        }
        if ui.take(Key::Backspace) {
            if self.selection.take().is_none() {
                self.input.backspace();
            }
            return;
        }
        if !alpha && self.handle_function_key(ui, shift) {
            return;
        }
        if !alpha && self.input.is_empty() && operator_pressed(ui) {
            self.insert("Ans");
        }
        while let Some(character) = ui.typed() {
            let mut buffer = [0u8; 4];
            self.insert(character.encode_utf8(&mut buffer));
        }
    }

    fn handle_navigation(&mut self, ui: &mut Ui, shift: bool) -> bool {
        if ui.take(Key::Back) {
            if self.selection.take().is_some() {
                return true;
            }
            if !self.input.is_empty() {
                self.input = Default::default();
            } else {
                ui.exit(0);
            }
            return true;
        }
        if ui.take(Key::Left) {
            if !self.select_previous_part() {
                if shift {
                    self.input.home(false)
                } else {
                    self.input.left()
                }
            }
            return true;
        }
        if ui.take(Key::Right) {
            if !self.select_next_part() {
                if shift {
                    self.input.home(true)
                } else {
                    self.input.right()
                }
            }
            return true;
        }
        if ui.take(Key::Up) {
            if self.selection.is_none() && self.input.vertical(true) {
                return true;
            }
            self.select_older();
            return true;
        }
        if ui.take(Key::Down) {
            if self.selection.is_none() {
                self.input.vertical(false);
            }
            self.select_newer();
            return true;
        }
        false
    }

    fn handle_function_key(&mut self, ui: &mut Ui, shift: bool) -> bool {
        if ui.take(Key::EE) {
            self.insert_scientific_notation();
        } else if ui.take(Key::Toolbox) {
            self.modal = Modal::ToolboxCategories;
        } else if ui.take(Key::Var) {
            if shift {
                self.insert("->")
            } else {
                self.modal = Modal::Variables
            }
        } else if ui.take(Key::Ans) {
            self.insert("Ans");
        } else if ui.take(Key::Sin) {
            self.insert(if shift { "asin(" } else { "sin(" });
        } else if ui.take(Key::Cos) {
            self.insert(if shift { "acos(" } else { "cos(" });
        } else if ui.take(Key::Tan) {
            self.insert(if shift { "atan(" } else { "tan(" });
        } else if ui.take(Key::Ln) {
            self.insert(if shift { "exp(" } else { "ln(" });
        } else if ui.take(Key::Log) {
            self.insert(if shift { "10^" } else { "log(" });
        } else if ui.take(Key::Sqrt) {
            if shift {
                self.input.node(Kind::Root, 0)
            } else {
                self.insert("√")
            }
        } else if ui.take(Key::Square) {
            self.insert("^2");
            self.input.right();
        } else if ui.take(Key::Exp) {
            self.insert(if shift { "i" } else { "e" });
        } else if ui.take(Key::Pi) {
            self.insert(if shift { "=" } else { "π" });
        } else if ui.take(Key::XNT) {
            self.cycle_variable();
        } else {
            return false;
        }
        true
    }

    fn cycle_variable(&mut self) {
        let previous = self.input.before();
        let next = match previous {
            Some('x') => "n",
            Some('n') => "t",
            _ => "x",
        };
        if matches!(previous, Some('x' | 'n' | 't')) {
            self.input.backspace();
        }
        self.insert(next);
    }
}

fn operator_pressed(ui: &Ui) -> bool {
    ui.pressed(Key::Plus)
        || ui.pressed(Key::Minus)
        || ui.pressed(Key::Multiplication)
        || ui.pressed(Key::Division)
        || ui.pressed(Key::Power)
}
