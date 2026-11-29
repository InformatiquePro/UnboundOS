// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

librecalc_abi::app!("Horloge", main, 1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Clock,
    Stopwatch,
}

/// Masques des 7 segments pour les chiffres 0..=9 :
/// bit 0: haut, 1: haut-droite, 2: bas-droite, 3: bas, 4: bas-gauche, 5: haut-gauche, 6: milieu
const SEGMENTS: [u8; 10] = [
    0b0111111, // 0
0b0000110, // 1
0b1011011, // 2
0b1001111, // 3
0b1100110, // 4
0b1101101, // 5
0b1111101, // 6
0b0000111, // 7
0b1111111, // 8
0b1101111, // 9
];

fn draw_digit(ui: &mut Ui, digit: u8, w: i16, h: i16, thick: i16, on: u16, off: u16) {
    let mask = SEGMENTS[(digit as usize) % 10];
    let seg_color = |bit: u8| if (mask >> bit) & 1 != 0 { on } else { off };
    let mid_h = (h - 3 * thick) / 2;
    let inner_w = w - 2 * thick;

    ui.column().width(w).height(h).show(|ui| {
        // Segment A (haut)
        ui.row().height(thick).show(|ui| {
            ui.column().width(thick).height(thick).show(|_| {});
            ui.column()
            .width(inner_w)
            .height(thick)
            .radius(2)
            .background(seg_color(0))
            .show(|_| {});
        });

        // Segments F (haut-gauche) et B (haut-droite)
        ui.row().height(mid_h).show(|ui| {
            ui.column()
            .width(thick)
            .height(mid_h)
            .radius(2)
            .background(seg_color(5))
            .show(|_| {});
            ui.column().width(inner_w).height(mid_h).show(|_| {});
            ui.column()
            .width(thick)
            .height(mid_h)
            .radius(2)
            .background(seg_color(1))
            .show(|_| {});
        });

        // Segment G (milieu)
        ui.row().height(thick).show(|ui| {
            ui.column().width(thick).height(thick).show(|_| {});
            ui.column()
            .width(inner_w)
            .height(thick)
            .radius(2)
            .background(seg_color(6))
            .show(|_| {});
        });

        // Segments E (bas-gauche) et C (bas-droite)
        ui.row().height(mid_h).show(|ui| {
            ui.column()
            .width(thick)
            .height(mid_h)
            .radius(2)
            .background(seg_color(4))
            .show(|_| {});
            ui.column().width(inner_w).height(mid_h).show(|_| {});
            ui.column()
            .width(thick)
            .height(mid_h)
            .radius(2)
            .background(seg_color(2))
            .show(|_| {});
        });

        // Segment D (bas)
        ui.row().height(thick).show(|ui| {
            ui.column().width(thick).height(thick).show(|_| {});
            ui.column()
            .width(inner_w)
            .height(thick)
            .radius(2)
            .background(seg_color(3))
            .show(|_| {});
        });
    });
}

fn draw_colon(ui: &mut Ui, h: i16, thick: i16, color: u16) {
    let gap = h / 4;
    ui.column()
    .width(thick + 2)
    .height(h)
    .align(Align::Center)
    .show(|ui| {
        ui.column().height(gap).show(|_| {});
        ui.column()
        .width(thick)
        .height(thick)
        .radius(thick as u16 / 2)
        .background(color)
        .show(|_| {});
        ui.column().height(gap).show(|_| {});
        ui.column()
        .width(thick)
        .height(thick)
        .radius(thick as u16 / 2)
        .background(color)
        .show(|_| {});
    });
}

fn main() -> u32 {
    let mut tab = Tab::Clock;
    let mut running = false;
    let mut start_us: u64 = 0;
    let mut accumulated_us: u64 = 0;

    graphite_ui::run(|ui| {
        // Quitte complètement l'application avec exit(0) sur la touche Home
        if ui.take(Key::Home) {
            let _ = librecalc_abi::exit(0);
        }

        // Navigation entre Horloge et Chronomètre avec Gauche / Droite
        if ui.take(Key::Right) {
            tab = match tab {
                Tab::Clock => Tab::Stopwatch,
                Tab::Stopwatch => Tab::Clock,
            };
        }
        if ui.take(Key::Left) {
            tab = match tab {
                Tab::Clock => Tab::Stopwatch,
                Tab::Stopwatch => Tab::Clock,
            };
        }

        let now_us = librecalc_abi::uptime().unwrap_or(0);

        if tab == Tab::Stopwatch {
            if ui.take(Key::OK) || ui.take(Key::EXE) {
                if running {
                    accumulated_us += now_us.saturating_sub(start_us);
                    running = false;
                } else {
                    start_us = now_us;
                    running = true;
                }
            }
            if ui.take(Key::Back) {
                running = false;
                accumulated_us = 0;
                start_us = now_us;
            }
        }

        let title = match tab {
            Tab::Clock => "Horloge",
            Tab::Stopwatch => "Chronomètre",
        };
        ui.status_bar(title);

        let theme_surface = ui.theme.surface;
        let text_color = ui.theme.text;
        let secondary = ui.theme.secondary;
        let accent = ui.theme.accent;
        let off_color = ui.theme.track;

        // Barre d'onglets en haut
        ui.row()
        .padding(12, 4)
        .gap(8)
        .align(Align::Center)
        .show(|ui| {
            let (c_bg, c_fg) = if tab == Tab::Clock {
                (accent, ui.theme.background)
            } else {
                (theme_surface, secondary)
            };
            ui.row()
            .background(c_bg)
            .radius(8)
            .padding(10, 4)
            .align(Align::Center)
            .show(|ui| {
                ui.text("Horloge").font(Font::SmallStrong).color(c_fg);
            });

            let (s_bg, s_fg) = if tab == Tab::Stopwatch {
                (accent, ui.theme.background)
            } else {
                (theme_surface, secondary)
            };
            ui.row()
            .background(s_bg)
            .radius(8)
            .padding(10, 4)
            .align(Align::Center)
            .show(|ui| {
                ui.text("Chronomètre").font(Font::SmallStrong).color(s_fg);
            });
        });

        // Zone centrale géante
        ui.column()
        .grow(1)
        .align(Align::Center)
        .show(|ui| {
            ui.spacer();
            match tab {
                Tab::Clock => {
                    let raw = librecalc_abi::get_time().unwrap_or(0);
                    let h = ((raw >> 16) & 0xFF) as u8;
                    let m = ((raw >> 8) & 0xFF) as u8;
                    let s = (raw & 0xFF) as u8;

                    // HH:MM en très grand (44x84 px par chiffre) + :SS à côté
                    ui.row().gap(6).align(Align::End).show(|ui| {
                        draw_digit(ui, h / 10, 44, 84, 7, text_color, off_color);
                        draw_digit(ui, h % 10, 44, 84, 7, text_color, off_color);
                        draw_colon(ui, 84, 7, accent);
                        draw_digit(ui, m / 10, 44, 84, 7, text_color, off_color);
                        draw_digit(ui, m % 10, 44, 84, 7, text_color, off_color);

                        ui.column().width(4).show(|_| {});
                        let sec_str = format!(":{:02}", s);
                        ui.text(&sec_str).font(Font::BodyStrong).color(accent);
                    });
                }
                Tab::Stopwatch => {
                    let total_us = if running {
                        accumulated_us + now_us.saturating_sub(start_us)
                    } else {
                        accumulated_us
                    };
                    let total_tenths = total_us / 100_000;
                    let tenths = (total_tenths % 10) as u8;
                    let total_secs = total_tenths / 10;
                    let secs = (total_secs % 60) as u8;
                    let mins = ((total_secs / 60) % 100) as u8;

                    // Force le rafraîchissement continu à 10 FPS tant que le chrono tourne
                    if running {
                        let _ = ui.animate(1, 100);
                    }

                    ui.row().gap(6).align(Align::End).show(|ui| {
                        draw_digit(ui, mins / 10, 42, 80, 7, text_color, off_color);
                        draw_digit(ui, mins % 10, 42, 80, 7, text_color, off_color);
                        draw_colon(ui, 80, 7, accent);
                        draw_digit(ui, secs / 10, 42, 80, 7, text_color, off_color);
                        draw_digit(ui, secs % 10, 42, 80, 7, text_color, off_color);

                        // Point décimal + dixième de seconde
                        ui.column()
                        .width(6)
                        .height(6)
                        .radius(3)
                        .background(accent)
                        .show(|_| {});
                        draw_digit(ui, tenths, 24, 46, 4, accent, off_color);
                    });

                    ui.column().height(10).show(|_| {});
                    let state_label = if running {
                        "En cours..."
                    } else if total_us > 0 {
                        "En pause"
                    } else {
                        "Prêt"
                    };
                    ui.text(state_label).font(Font::SmallStrong).color(secondary);
                }
            }
            ui.spacer();
        });

        // Aide des touches en bas
        match tab {
            Tab::Clock => ui.hints(&[("◀/▶", "Chrono"), ("Home", "Quitter")]),
                     Tab::Stopwatch => ui.hints(&[
                         ("OK", if running { "Pause" } else { "Démarrer" }),
                                                ("Retour", "Zéro"),
                                                ("◀/▶", "Horloge"),
                     ]),
        }
    })
}
