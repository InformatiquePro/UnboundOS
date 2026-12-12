// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;

use crate::{
    add_modal, delete_modal, initials_modal,
    model::{Modal, State},
    options_modal, strings, table_settings,
};

pub(crate) fn draw(ui: &mut Ui, state: &mut State, strings: &strings::Strings) {
    match core::mem::replace(&mut state.modal, Modal::None) {
        Modal::None => {}
        Modal::AddKind(selected) => add_modal::draw(ui, state, strings, selected),
        Modal::ConfirmDelete { sequence, selected } => {
            delete_modal::draw(ui, state, strings, sequence, selected);
        }
        Modal::Options { sequence, row } => {
            options_modal::draw(ui, state, strings, sequence, row);
        }
        Modal::Initials {
            sequence,
            field,
            values,
            buffer,
        } => initials_modal::draw(ui, state, sequence, field, values, buffer),
        Modal::TableSettings { field, start, end } => {
            table_settings::draw(ui, state, strings, field, start, end);
        }
    }
}
