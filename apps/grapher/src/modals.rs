// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;

use crate::{
    function_options,
    model::{Modal, State},
    strings, table_settings, template_picker,
};

pub(crate) fn draw(ui: &mut Ui, state: &mut State, strings: &strings::Strings) {
    let modal = core::mem::replace(&mut state.modal, Modal::None);
    match modal {
        Modal::None => {}
        Modal::Templates(selected) => template_picker::draw(ui, state, strings, selected),
        Modal::TableSettings(field, buffer) => {
            table_settings::draw(ui, state, strings, field, buffer);
        }
        Modal::FunctionOptions {
            function,
            row,
            buffer,
        } => function_options::draw(ui, state, strings, function, row, buffer),
    }
}

pub(crate) fn is_numeric_character(character: char) -> bool {
    character.is_ascii_digit() || matches!(character, '.' | ',' | '-' | '+' | 'e' | 'E')
}
