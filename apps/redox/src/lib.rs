// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod analysis;
mod app;
mod balance;
mod chemistry;
mod editor;
mod elements;
mod equation;
mod error;
mod formula;
mod half_reaction;
mod math_bridge;
mod modals;
mod model;
mod normalize;
mod presets;
mod strings;
mod view;

use graphite_ui::{Icon, color::SKY_500};

librecalc_abi::app!(
    strings::APP_NAMES,
    app::main,
    graphite_ui::app_icon(Icon::Sigma, SKY_500)
);
