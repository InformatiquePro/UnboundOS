// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use librecalc_abi::Key;

use crate::{
    constants::{MAX_EXPR, MAX_FUNCS, TEMPLATES},
    model::{Function, State},
};

fn move_left(text: &str, cursor: usize) -> usize {
    let mut index = cursor.min(text.len());
    if index == 0 {
        return 0;
    }
    index -= 1;
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn move_right(text: &str, cursor: usize) -> usize {
    let mut index = cursor.min(text.len());
    if index >= text.len() {
        return text.len();
    }
    index += 1;
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn insert_text(state: &mut State, text: &str) {
    let Some(function) = state.functions.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(function.text.len());
    if !function.text.is_char_boundary(cursor) || function.text.len() + text.len() > MAX_EXPR {
        return;
    }
    function.text.insert_str(cursor, text);
    state.cursor = cursor + text.len();
    state.dirty = true;
}

fn insert_char(state: &mut State, character: char) {
    let Some(function) = state.functions.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(function.text.len());
    if !function.text.is_char_boundary(cursor)
        || function.text.len() + character.len_utf8() > MAX_EXPR
    {
        return;
    }
    function.text.insert(cursor, character);
    state.cursor = cursor + character.len_utf8();
    state.dirty = true;
}

fn backspace(state: &mut State) {
    let Some(function) = state.functions.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(function.text.len());
    if cursor == 0 {
        return;
    }
    let start = move_left(&function.text, cursor);
    function.text.remove(start);
    state.cursor = start;
    state.dirty = true;
}

pub(crate) fn handle(ui: &mut Ui, state: &mut State) {
    if state.selected >= state.functions.len() {
        state.editing = false;
        return;
    }
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.editing = false;
        return;
    }
    state.cursor = state.cursor.min(state.functions[state.selected].text.len());
    if ui.take(Key::Left) {
        state.cursor = move_left(&state.functions[state.selected].text, state.cursor);
    }
    if ui.take(Key::Right) {
        state.cursor = move_right(&state.functions[state.selected].text, state.cursor);
    }
    if ui.take(Key::Backspace) {
        backspace(state);
    }
    let _ = ui.take(Key::Up);
    let _ = ui.take(Key::Down);

    let shift = ui.held(Key::ShiftOn);
    if ui.take(Key::Sin) {
        insert_text(state, if shift { "asin(" } else { "sin(" });
    }
    if ui.take(Key::Cos) {
        insert_text(state, if shift { "acos(" } else { "cos(" });
    }
    if ui.take(Key::Tan) {
        insert_text(state, if shift { "atan(" } else { "tan(" });
    }
    if ui.take(Key::Ln) {
        insert_text(state, if shift { "exp(" } else { "ln(" });
    }
    if ui.take(Key::Log) {
        insert_text(state, if shift { "10^" } else { "log(" });
    }
    if ui.take(Key::Sqrt) {
        insert_text(state, if shift { "^0.5" } else { "sqrt(" });
    }
    if ui.take(Key::Square) {
        insert_text(state, "^2");
    }
    if ui.take(Key::Pi) {
        insert_text(state, "π");
    }
    if ui.take(Key::Exp) {
        insert_text(state, if shift { "i" } else { "e" });
    }
    if ui.take(Key::XNT) {
        insert_text(state, "x");
    }
    if ui.take(Key::Ans) {
        insert_text(state, "Ans");
    }
    while let Some(character) = ui.typed() {
        insert_char(state, character);
    }
}

pub(crate) fn add_function(state: &mut State, template: usize) {
    if state.functions.len() >= MAX_FUNCS {
        return;
    }
    let text = TEMPLATES.get(template).copied().unwrap_or("");
    state.functions.push(Function::new(text));
    state.selected = state.functions.len() - 1;
    state.editing = true;
    state.cursor = state.functions[state.selected].text.len();
    state.dirty = true;
}
