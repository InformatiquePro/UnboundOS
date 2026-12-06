// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

use graphite_ui::{color::BLUE_500, Icon};
use librecalc_abi::Key;

librecalc_abi::app!("Hello World", main, graphite_ui::app_icon(Icon::Smile, BLUE_500));

fn main() -> u32 {
    graphite_ui::run(|ui| {
        if ui.pressed(Key::Back) {
            ui.exit(0);
        }
        ui.status_bar("Hello World");
        ui.column().padding(16, 16).show(|ui| {
            ui.text("Hello World!");
            ui.text("This app was built for UnboundOS.");
        });
    })
}
