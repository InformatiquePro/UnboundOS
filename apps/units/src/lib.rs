// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod app;
mod catalog;
mod conversion;
mod dimension;
mod editor;
mod engine;
mod error;
mod formatting;
mod input_view;
mod lexer;
mod math_bridge;
mod modals;
mod normalize;
mod parser;
mod presets;
mod request;
mod strings;
mod unit_parser;
mod view;

use graphite_ui::{Icon, color::AMBER_600};

librecalc_abi::app!(
    "Units",
    app::main,
    graphite_ui::app_icon(Icon::Ruler, AMBER_600)
);
