// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::vec::Vec;
use graphite_ui::{Align, Font, Icon, color::*};
use librecalc_abi::{AppHeader, Key};

librecalc_abi::app!("Home", main, 0);

const POWER_HOLD_US: u64 = 3_000_000; // 3 secondes

fn main() -> u32 {
    let mut headers = [0; 64];
    let count = librecalc_abi::apps(&mut headers).unwrap_or(0) as usize;
    unsafe extern "C" {
        static __app_header: AppHeader;
    }
    let apps: Vec<&AppHeader> = headers[..count.min(64)]
    .iter()
    .map(|&address| unsafe { &*(address as *const AppHeader) })
    .filter(|&app| !core::ptr::eq(app, &raw const __app_header))
    .collect();

    let mut hold_since: Option<u64> = None;
    let mut show_power_menu = false;

    graphite_ui::run(|ui| {
        let now = librecalc_abi::uptime().unwrap_or(0);
        let keys = librecalc_abi::keyboard_scan().unwrap_or(0);

        if !show_power_menu {
            if Key::Home.is_pressed(keys) {
                let start = *hold_since.get_or_insert(now);
                if now.saturating_sub(start) >= POWER_HOLD_US {
                    show_power_menu = true;
                    hold_since = None;
                }
            } else {
                hold_since = None;
            }
        }

        let surface = ui.theme.surface;
        if let Some(start) = hold_since {
            let elapsed = (now.saturating_sub(start) / 1_000_000).min(3);
            let status = format!("LibreCalc  (Home: {elapsed}s / 3s)");
            ui.status_bar(&status);
        } else {
            ui.status_bar("LibreCalc");
        }

        ui.column().scroll().grow(1).padding(10, 4).show(|ui| {
            if apps.is_empty() {
                ui.text("No apps installed??");
            }
            ui.grid(3).gap(8).show(|ui| {
                for app in &apps {
                    let icon = app.icon();
                    let (color, icon) =
                    ((icon >> 16) as u16, Icon::ALL.get(icon as usize & 0xFFFF));
                    let tile = ui.column().focusable().background(surface).radius(14);
                    let response = tile.padding(0, 12).gap(8).align(Align::Center).show(|ui| {
                        ui.column()
                        .background(color)
                        .radius(12)
                        .padding(8, 8)
                        .show(|ui| {
                            ui.icon(*icon.unwrap_or(&Icon::CircleDashed))
                            .size(24)
                            .color(WHITE);
                        });
                        ui.text(app.name()).font(Font::BodyStrong);
                    });
                    if response.clicked && !show_power_menu {
                        hold_since = None;
                        let _ = ui.launch(app.address());
                    }
                }
            });
        });

        if show_power_menu {
            let items = ["Annuler", "Redémarrer (Bootloader)", "Éteindre"];
            ui.menu("Alimentation", &items).on_change(|picked| {
                show_power_menu = false;
                match picked {
                    Some(1) => {
                        let _ = librecalc_abi::reset();
                    }
                    Some(2) => {
                        let _ = librecalc_abi::power_off();
                    }
                    _ => {}
                }
            });
        }
    })
}
