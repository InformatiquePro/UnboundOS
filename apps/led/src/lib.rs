// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use graphite_ui::{Align, Font, Icon, color::ROSE_500};
use librecalc_abi::setting;

librecalc_abi::app!(
    "LED RGB",
    main,
    graphite_ui::app_icon(Icon::CircleDashed, ROSE_500)
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Solid,
    Blink,
    Breathe,
    Rainbow,
    Police,
}

impl Effect {
    const ALL: [Effect; 5] = [
        Effect::Solid,
        Effect::Blink,
        Effect::Breathe,
        Effect::Rainbow,
        Effect::Police,
    ];

    fn name(self) -> &'static str {
        match self {
            Effect::Solid => "Fixe",
            Effect::Blink => "Clignotement",
            Effect::Breathe => "Respiration",
            Effect::Rainbow => "Dégradé Arc-en-ciel",
            Effect::Police => "Gyrophare Police",
        }
    }

    fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|&e| e == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

fn pack_rgb565(r: u8, g: u8, b: u8) -> u16 {
    let r5 = u16::from(r.min(31));
    let g6 = u16::from(g.min(63));
    let b5 = u16::from(b.min(31));
    (r5 << 11) | (g6 << 5) | b5
}

/// Convertit une teinte 0..360 en RGB565 saturé
fn hsv_to_rgb565(hue: u32) -> u16 {
    let h = hue % 360;
    let sector = h / 60;
    let f = h % 60; // 0..59
    let up31 = ((f * 31) / 59) as u8;
    let down31 = (31 - up31) as u8;
    let up63 = ((f * 63) / 59) as u8;
    let down63 = (63 - up63) as u8;

    match sector {
        0 => pack_rgb565(31, up63, 0),
        1 => pack_rgb565(down31, 63, 0),
        2 => pack_rgb565(0, 63, up31),
        3 => pack_rgb565(0, down63, 31),
        4 => pack_rgb565(up31, 0, 31),
        _ => pack_rgb565(31, 0, down31),
    }
}

fn compute_led_color(effect: Effect, r: u8, g: u8, b: u8, speed: u8, now_ms: u64) -> u16 {
    let spd = u64::from(speed.max(1));
    match effect {
        Effect::Solid => pack_rgb565(r, g, b),
        Effect::Blink => {
            let period_ms = 1200 / spd;
            if (now_ms / period_ms.max(80)) % 2 == 0 {
                pack_rgb565(r, g, b)
            } else {
                0
            }
        }
        Effect::Breathe => {
            // Onde triangulaire 0..100..0
            let cycle_ms = 2400 / spd;
            let phase = (now_ms % cycle_ms.max(200)) * 200 / cycle_ms.max(200);
            let level = if phase < 100 { phase } else { 200 - phase } as u32;
            let sr = (u32::from(r) * level / 100) as u8;
            let sg = (u32::from(g) * level / 100) as u8;
            let sb = (u32::from(b) * level / 100) as u8;
            pack_rgb565(sr, sg, sb)
        }
        Effect::Rainbow => {
            let hue = ((now_ms * spd / 15) % 360) as u32;
            hsv_to_rgb565(hue)
        }
        Effect::Police => {
            let step = (now_ms * spd / 140) % 6;
            match step {
                0 | 2 => pack_rgb565(31, 0, 0), // Rouge
                3 | 5 => pack_rgb565(0, 0, 31), // Bleu
                _ => 0,
            }
        }
    }
}

fn main() -> u32 {
    let mut r: u8 = 0;
    let mut g: u8 = 45;
    let mut b: u8 = 31;
    let mut effect = Effect::Rainbow;
    let mut speed: u8 = 3; // 1..=10
    let mut keep_on_exit = true;

    let exit_code = graphite_ui::run(|ui| {
        let exam_active = librecalc_abi::setting(setting::EXAM_MODE) == Ok(1);
        let now_ms = librecalc_abi::uptime().unwrap_or(0) / 1_000;

        ui.status_bar("LED RGB");

        let surface = ui.theme.surface;
        let secondary = ui.theme.secondary;

        if exam_active {
            // Verrouillage complet tant que le mode examen est activé
            ui.column()
            .grow(1)
            .padding(14, 12)
            .gap(10)
            .align(Align::Center)
            .show(|ui| {
                ui.icon(Icon::Lock).size(32).color(0xF800u16);
                ui.text("Application désactivée")
                .font(Font::BodyStrong)
                .color(0xF800u16);
                ui.text("Le mode examen est actif. La LED est réservée au clignotement orange réglementaire.")
                .font(Font::Small)
                .color(secondary);
                if ui.button("Quitter").clicked {
                    ui.exit(0);
                }
            });
            return;
        }

        let active_color = compute_led_color(effect, r, g, b, speed, now_ms);
        let _ = librecalc_abi::set_led(u32::from(active_color));

        ui.column().scroll().grow(1).padding(10, 6).gap(6).show(|ui| {
            // Aperçu visuel en direct de la couleur envoyée à la LED
            ui.row()
            .background(surface)
            .radius(10)
            .padding(10, 8)
            .gap(10)
            .align(Align::Center)
            .show(|ui| {
                ui.column()
                .width(22)
                .height(22)
                .radius(11)
                .background(active_color)
                .show(|_| {});
                ui.text(effect.name()).font(Font::BodyStrong).grow(1);
                let hex = format!("#{:04X}", active_color);
                ui.text(&hex).font(Font::Small).color(secondary);
            });

            // Sélecteur d'effet
            if ui
                .list_row(Icon::Play, "Animation", effect.name())
                .clicked
                {
                    effect = effect.next();
                }

                // Vitesse d'animation
                ui.slider("Vitesse", i16::from(speed), 10)
                .on_change(|v| speed = v.clamp(1, 10) as u8);

            // Préréglages rapides
            ui.row().gap(4).show(|ui| {
                if ui.button("Rouge").clicked {
                    (r, g, b) = (31, 0, 0);
                    if effect == Effect::Rainbow || effect == Effect::Police {
                        effect = Effect::Solid;
                    }
                }
                if ui.button("Vert").clicked {
                    (r, g, b) = (0, 63, 0);
                    if effect == Effect::Rainbow || effect == Effect::Police {
                        effect = Effect::Solid;
                    }
                }
                if ui.button("Bleu").clicked {
                    (r, g, b) = (0, 0, 31);
                    if effect == Effect::Rainbow || effect == Effect::Police {
                        effect = Effect::Solid;
                    }
                }
                if ui.button("Éteindre").clicked {
                    (r, g, b) = (0, 0, 0);
                    effect = Effect::Solid;
                }
            });

            // Curseurs R / G / B manuels
            ui.slider("Rouge (R)", i16::from(r), 31)
            .on_change(|v| r = v.clamp(0, 31) as u8);
            ui.slider("Vert (G)", i16::from(g), 63)
            .on_change(|v| g = v.clamp(0, 63) as u8);
            ui.slider("Bleu (B)", i16::from(b), 31)
            .on_change(|v| b = v.clamp(0, 31) as u8);

            // Option de maintien en quittant l'application
            ui.toggle("Garder allumée en quittant", keep_on_exit)
            .on_change(|v| keep_on_exit = v);
        });
    });

    if !keep_on_exit {
        let _ = librecalc_abi::set_led(0);
    }
    exit_code
}
