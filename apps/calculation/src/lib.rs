// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

mod app;
mod editor;
mod evaluation;
mod formats;
mod history;
mod input;
mod modals;
mod strings;
mod toolbox;
mod view;

use alloc::boxed::Box;
use graphite_ui::{Icon, color::AMBER_600};

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::Calculator, AMBER_600),
    EXAM
);

fn main() -> u32 {
    let mut app = Box::new(app::CalculatorApp::new());
    graphite_ui::run(|ui| view::render(ui, &mut app))
}
