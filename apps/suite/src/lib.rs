// SPDX-License-Identifier: GPL-3.0-only
//! Explicit and recursive sequences: editor, table and graph.

#![no_std]

extern crate alloc;

mod add_modal;
mod app;
mod compiler;
mod constants;
mod delete_modal;
mod drawing;
mod editor;
mod evaluation;
mod expressions_view;
mod graph_grid;
mod graph_math;
mod graph_view;
mod initials_modal;
mod input;
mod modals;
mod model;
mod numbers;
mod options_modal;
mod sequence_math;
mod sequence_names;
mod sequences;
mod strings;
mod table;
mod table_settings;
mod table_view;
mod trace;
mod view;
mod window;

use graphite_ui::{Icon, color::VIOLET_500};

librecalc_abi::app!(
    strings::APP_NAMES,
    app::main,
    graphite_ui::app_icon(Icon::ChartSpline, VIOLET_500),
    EXAM
);
