// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use librecalc_abi::Key;

use crate::{constants::MAX_EXPR, model::State};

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
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if sequence.text.len() + text.len() > MAX_EXPR || !sequence.text.is_char_boundary(cursor) {
        return;
    }
    sequence.text.insert_str(cursor, text);
    state.cursor = cursor + text.len();
    state.dirty = true;
    state.graph_auto = true;
}

fn insert_character(state: &mut State, character: char) {
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if sequence.text.len() + character.len_utf8() > MAX_EXPR
        || !sequence.text.is_char_boundary(cursor)
    {
        return;
    }
    sequence.text.insert(cursor, character);
    state.cursor = cursor + character.len_utf8();
    state.dirty = true;
    state.graph_auto = true;
}

fn backspace(state: &mut State) {
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if cursor == 0 {
        return;
    }
    let start = move_left(&sequence.text, cursor);
    sequence.text.remove(start);
    state.cursor = start;
    state.dirty = true;
    state.graph_auto = true;
}

pub(crate) fn handle(ui: &mut Ui, state: &mut State) {
    if state.selected >= state.sequences.len() {
        state.editing = false;
        return;
    }
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.editing = false;
        return;
    }
    state.cursor = state.cursor.min(state.sequences[state.selected].text.len());
    if ui.take(Key::Left) {
        state.cursor = move_left(&state.sequences[state.selected].text, state.cursor);
    }
    if ui.take(Key::Right) {
        state.cursor = move_right(&state.sequences[state.selected].text, state.cursor);
    }
    if ui.take(Key::Backspace) {
        backspace(state);
    }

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
    if ui.take(Key::Sqrt) {
        insert_text(state, if shift { "^0.5" } else { "sqrt(" });
    }
    if ui.take(Key::Square) {
        insert_text(state, "^2");
    }
    if ui.take(Key::XNT) {
        insert_text(state, "n");
    }
    while let Some(character) = ui.typed() {
        insert_character(state, character);
    }
}
