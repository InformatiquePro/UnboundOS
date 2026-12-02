// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use graphite_ui::{Align, Font, Icon, color::ROSE_500};
use librecalc_abi::{Key, setting};


librecalc_abi::app!(
    "LED RGB",
    main,
    graphite_ui::app_icon(Icon::CircleDashed, ROSE_500)
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Effect {
    Solid = 0,
    Blink = 1,
    Breathe = 2,
    Rainbow = 3,
    Police = 4,
}

impl Effect {
    const ALL: [Effect; 5] = [
        Effect::Solid,
        Effect::Blink,
        Effect::Breathe,
        Effect::Rainbow,
        Effect::Police,
    ];

    fn name(self, fr: bool) -> &'static str {
        match (self, fr) {
            (Effect::Solid, true) => "Fixe",
            (Effect::Solid, false) => "Solid",
            (Effect::Blink, true) => "Clignotement",
            (Effect::Blink, false) => "Blink",
            (Effect::Breathe, true) => "Respiration",
            (Effect::Breathe, false) => "Breathe",
            (Effect::Rainbow, true) => "Arc-en-ciel",
            (Effect::Rainbow, false) => "Rainbow",
            (Effect::Police, true) => "Police",
            (Effect::Police, false) => "Police",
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

fn pack_led_config(r: u8, g: u8, b: u8, effect: Effect, speed: u8, keep_on_exit: bool) -> u32 {
    let rgb565 = u32::from(pack_rgb565(r, g, b));
    let eff = (effect as u32) & 0x0F;
    let spd = u32::from(speed.clamp(1, 10)) & 0x0F;
    let keep = u32::from(keep_on_exit);
    rgb565 | (eff << 16) | (spd << 20) | (keep << 24)
}

fn main() -> u32 {
    let mut r: u8 = 0;
    let mut g: u8 = 45;
    let mut b: u8 = 31;
    let mut effect = Effect::Rainbow;
    let mut speed: u8 = 3;
    let mut keep_on_exit = true;

    graphite_ui::run(|ui| {
        if ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
            return;
        }
        let fr = librecalc_abi::setting(setting::LANGUAGE) == Ok(0);
        let exam_active = librecalc_abi::setting(setting::EXAM_MODE) == Ok(1);

        ui.status_bar("LED RGB");

        let surface = ui.theme.surface;
        let secondary = ui.theme.secondary;

        if exam_active {
            ui.column()
            .grow(1)
            .padding(16, 16)
            .gap(8)
            .align(Align::Center)
            .show(|ui| {
                ui.icon(Icon::Lock).size(32).color(0xF800u16);
                ui.text(if fr {
                    "Application désactivée"
                } else {
                    "Application disabled"
                })
                .font(Font::BodyStrong)
                .color(0xF800u16);

                ui.text(if fr {
                    "Le mode examen est activé."
                } else {
                    "Exam mode is currently active."
                })
                .font(Font::Small)
                .color(secondary);

                ui.text(if fr {
                    "La LED est réservée au mode examen."
                } else {
                    "The LED is reserved for exam mode."
                })
                .font(Font::Small)
                .color(secondary);

                if ui.button(if fr { "Quitter" } else { "Exit" }).clicked {
                    ui.exit(0);
                }
            });
            return;
        }

        let preview_color = pack_rgb565(r, g, b);
        let config = pack_led_config(r, g, b, effect, speed, keep_on_exit);
        let _ = librecalc_abi::set_led(config);

        ui.column().scroll().grow(1).padding(10, 6).gap(6).show(|ui| {
            // Aperçu de la couleur sélectionnée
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
                .background(preview_color)
                .show(|_| {});
                ui.text(effect.name(fr)).font(Font::BodyStrong).grow(1);
                let hex = format!("#{:04X}", preview_color);
                ui.text(&hex).font(Font::Small).color(secondary);
            });

            // Sélecteur d'effet
            if ui
                .list_row(
                    Icon::CircleDashed,
                    if fr { "Animation" } else { "Effect" },
                        effect.name(fr),
                )
                .clicked
                {
                    effect = effect.next();
                }

                // Vitesse d'animation
                ui.slider(if fr { "Vitesse" } else { "Speed" }, i16::from(speed), 10)
                .on_change(|v| speed = v.clamp(1, 10) as u8);

                // Curseurs R / G / B
                ui.slider(if fr { "Rouge (R)" } else { "Red (R)" }, i16::from(r), 31)
                .on_change(|v| r = v.clamp(0, 31) as u8);
                ui.slider(if fr { "Vert (G)" } else { "Green (G)" }, i16::from(g), 63)
                .on_change(|v| g = v.clamp(0, 63) as u8);
                ui.slider(if fr { "Bleu (B)" } else { "Blue (B)" }, i16::from(b), 31)
                .on_change(|v| b = v.clamp(0, 31) as u8);

                // Maintien en quittant
                ui.toggle(
                    if fr {
                        "Garder actif en quittant"
                    } else {
                        "Keep active on exit"
                    },
                    keep_on_exit,
                )
                .on_change(|v| keep_on_exit = v);
        });
    })
}
