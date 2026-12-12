// SPDX-License-Identifier: GPL-3.0-only
//! Grapher: expression editor, graph, trace and value table.

#![no_std]

extern crate alloc;

mod app;
mod classification;
mod compiler;
mod constants;
mod drawing;
mod editor;
mod formula;
mod function_options;
mod graph_grid;
mod graph_math;
mod graph_view;
mod input;
mod modals;
mod model;
mod numbers;
mod strings;
mod table_settings;
mod table_view;
mod template_picker;
mod trace;
mod view;
mod window;

use graphite_ui::{Icon, color::EMERALD_600};

librecalc_abi::app!(
    strings::APP_NAMES,
    app::main,
    graphite_ui::app_icon(Icon::ChartSpline, EMERALD_600),
    EXAM
);
