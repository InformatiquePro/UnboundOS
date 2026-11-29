// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::ToString;
use graphite_ui::{Align, Font, Icon};
use librecalc_abi::{Key, setting};

librecalc_abi::app!("Paramètres", main, 1);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Precision,
    Time,
    Exam,
    UsbTransfer,
    About,
    Contributors,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lang {
    Fr,
    En,
}

impl Lang {
    fn current() -> Self {
        if librecalc_abi::setting(setting::LANGUAGE) == Ok(1) {
            Lang::En
        } else {
            Lang::Fr
        }
    }

    fn tr(self, fr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Fr => fr,
            Lang::En => en,
        }
    }
}

fn read_u32(key: u32, default: u32) -> u32 {
    librecalc_abi::setting(key).unwrap_or(default)
}

fn get_precision() -> u32 {
    let raw = read_u32(setting::PRECISION, 10);
    if (1..=14).contains(&raw) { raw } else { 10 }
}

fn get_brightness() -> i16 {
    let raw = read_u32(setting::BRIGHTNESS, 80);
    if raw == 0 {
        80
    } else {
        (raw.min(100)) as i16
    }
}

fn parse_precision_safe(input: &str) -> Option<u32> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let val: i32 = trimmed.parse().ok()?;
    if (1..=14).contains(&val) {
        Some(val as u32)
    } else {
        None
    }
}

struct Contributor {
    github: &'static str,
    role_fr: &'static str,
    role_en: &'static str,
    avatar: &'static [u8],
}

const CONTRIBUTORS: &[Contributor] = &[
    Contributor {
        github: "@andr3i1010",
        role_fr: "Dev",
        role_en: "Dev",
        avatar: include_bytes!("img/andr3i1010.rgb565"),
    },
    Contributor {
        github: "@InformatiquePro",
        role_fr: "Dev",
        role_en: "Dev",
        avatar: include_bytes!("img/ipro.rgb565"),
    },

];

fn main() -> u32 {
    let mut page = Page::Main;
    let mut precision_input = format!("{}", get_precision());
    let mut precision_error = false;
    let mut usb_pending = false;
    let mut usb_active = false;
    let mut usb_last_bytes: Option<u32> = None;

    graphite_ui::run(|ui| {
        let lang = Lang::current();

        // Exécute le mode DFU externe après que l'écran d'état ait été dessiné
        if usb_active {
            let transferred = librecalc_abi::usb_transfer().unwrap_or(0);
            usb_last_bytes = Some(transferred);
            usb_active = false;
        }
        if usb_pending {
            usb_pending = false;
            usb_active = true;
        }

        // Quitte l'application sur pression de la touche Home
        if !usb_active && !usb_pending && ui.take(Key::Home) {
            let _ = librecalc_abi::exit(0);
        }

        if page != Page::Main && !usb_active && !usb_pending && ui.take(Key::Back) {
            page = if page == Page::Contributors {
                Page::About
            } else {
                Page::Main
            };
            precision_error = false;
        }

        let exam_active = read_u32(setting::EXAM_MODE, 0) == 1;
        let now_ms = librecalc_abi::uptime().unwrap_or(0) / 1_000;
        let led_on = exam_active && ((now_ms / 400) % 2 == 0);

        let title = match page {
            Page::Main => lang.tr("Paramètres", "Settings"),
                     Page::Precision => lang.tr("Chiffres significatifs", "Significant figures"),
                     Page::Time => lang.tr("Régler l'heure", "Set time"),
                     Page::Exam => lang.tr("Mode examen", "Exam mode"),
                     Page::UsbTransfer => lang.tr("Transfert USB (DFU)", "USB Transfer (DFU)"),
                     Page::About => lang.tr("À propos", "About"),
                     Page::Contributors => lang.tr("Contributeurs", "Contributors"),
        };
        ui.status_bar(title);

        let surface = ui.theme.surface;
        let secondary = ui.theme.secondary;
        let accent = ui.theme.accent;
        let danger = 0xF800u16;

        if exam_active {
            let led_color = if led_on { danger } else { surface };
            ui.row()
            .background(surface)
            .padding(10, 4)
            .gap(8)
            .align(Align::Center)
            .show(|ui| {
                ui.column()
                .width(10)
                .height(10)
                .radius(5)
                .background(led_color)
                .show(|_| {});
                ui.text(lang.tr(
                    "Mode examen actif (Démo)",
                                "Exam mode active (Demo)",
                ))
                .font(Font::Small)
                .color(danger)
                .grow(1);
            });
        }

        ui.column().scroll().grow(1).padding(10, 6).gap(6).show(|ui| {
            match page {
                Page::Main => {
                    // 1. Unité d'angle
                    let angle_opts = [
                        lang.tr("Radians", "Radians"),
                                                                lang.tr("Degrés", "Degrees"),
                                                                lang.tr("Grad", "Gradians"),
                    ];
                    let angle_idx = (read_u32(setting::ANGLE_UNIT, 0) as usize) % angle_opts.len();
                    if ui
                        .list_row(
                            Icon::CircleDashed,
                            lang.tr("Unité d'angle", "Angle measure"),
                                  angle_opts[angle_idx],
                        )
                        .clicked
                        {
                            let next = (angle_idx + 1) % angle_opts.len();
                            let _ = librecalc_abi::set_setting(setting::ANGLE_UNIT, next as u32);
                        }

                        // 2. Format de résultat
                        let fmt_opts = [
                            lang.tr("Décimal", "Decimal"),
                                                                lang.tr("Scientifique", "Scientific"),
                                                                lang.tr("Ingénieur", "Engineering"),
                        ];
                        let fmt_idx = (read_u32(setting::DISPLAY_MODE, 0) as usize) % fmt_opts.len();
                        if ui
                            .list_row(
                                Icon::CircleDashed,
                                lang.tr("Format résultat", "Result format"),
                                      fmt_opts[fmt_idx],
                            )
                            .clicked
                            {
                                let next = (fmt_idx + 1) % fmt_opts.len();
                                let _ = librecalc_abi::set_setting(setting::DISPLAY_MODE, next as u32);
                            }

                            // 3. Chiffres significatifs (1..=14)
                            let prec_val = format!("{}", get_precision());
                            if ui
                                .list_row(
                                    Icon::CircleDashed,
                                    lang.tr("Chiffres signif.", "Significant figs"),
                                          &prec_val,
                                )
                                .clicked
                                {
                                    precision_input = get_precision().to_string();
                                    precision_error = false;
                                    page = Page::Precision;
                                }

                                // 4. Format d'écriture
                                let input_opts = [
                                    lang.tr("Naturelle", "Natural"),
                                                                lang.tr("En ligne", "Linear"),
                                ];
                                let input_idx =
                                (read_u32(setting::INPUT_FORMAT, 0) as usize) % input_opts.len();
                                if ui
                                    .list_row(
                                        Icon::CircleDashed,
                                        lang.tr("Format écriture", "Input format"),
                                              input_opts[input_idx],
                                    )
                                    .clicked
                                    {
                                        let next = (input_idx + 1) % input_opts.len();
                                        let _ = librecalc_abi::set_setting(setting::INPUT_FORMAT, next as u32);
                                    }

                                    // 5. Forme complexe
                                    let cplx_opts = [
                                        lang.tr("Réel", "Real"),
                                                                lang.tr("Algébrique", "Cartesian"),
                                                                lang.tr("Exponentielle", "Polar"),
                                    ];
                                    let cplx_idx =
                                    (read_u32(setting::COMPLEX_FORMAT, 0) as usize) % cplx_opts.len();
                                    if ui
                                        .list_row(
                                            Icon::CircleDashed,
                                            lang.tr("Forme complexe", "Complex format"),
                                                  cplx_opts[cplx_idx],
                                        )
                                        .clicked
                                        {
                                            let next = (cplx_idx + 1) % cplx_opts.len();
                                            let _ = librecalc_abi::set_setting(setting::COMPLEX_FORMAT, next as u32);
                                        }

                                        // 6. Thème clair / sombre
                                        let light = librecalc_abi::setting(setting::THEME) == Ok(1);
                                        ui.toggle(lang.tr("Thème clair", "Light theme"), light)
                                        .on_change(|light| {
                                            let _ = librecalc_abi::set_setting(setting::THEME, light.into());
                                        });

                                        // 7. Luminosité (Slider)
                                        let bright = get_brightness();
                                        ui.slider(lang.tr("Luminosité", "Brightness"), bright, 100)
                                        .on_change(|new_val| {
                                            let clamped = new_val.clamp(5, 100) as u32;
                                            let _ = librecalc_abi::set_setting(setting::BRIGHTNESS, clamped);
                                        });

                                        // 8. Police Python
                                        let py_opts = [lang.tr("Grand", "Large"), lang.tr("Petit", "Small")];
                                        let py_idx = (read_u32(setting::PYTHON_FONT, 0) as usize) % py_opts.len();
                                        if ui
                                            .list_row(
                                                Icon::CircleDashed,
                                                lang.tr("Police Python", "Python font"),
                                                      py_opts[py_idx],
                                            )
                                            .clicked
                                            {
                                                let next = (py_idx + 1) % py_opts.len();
                                                let _ = librecalc_abi::set_setting(setting::PYTHON_FONT, next as u32);
                                            }

                                            // 9. Langue
                                            let lang_label = match lang {
                                                Lang::Fr => "Français",
                                                Lang::En => "English",
                                            };
                                            if ui
                                                .list_row(
                                                    Icon::CircleDashed,
                                                    lang.tr("Langue", "Language"),
                                                          lang_label,
                                                )
                                                .clicked
                                                {
                                                    let next = if lang == Lang::Fr { 1 } else { 0 };
                                                    let _ = librecalc_abi::set_setting(setting::LANGUAGE, next);
                                                }

                                                // Heure (RTC)
                                                let raw_time = librecalc_abi::get_time().unwrap_or(0);
                                                let cur_h = (raw_time >> 16) & 0xFF;
                                                let cur_m = (raw_time >> 8) & 0xFF;
                                                let time_str = format!("{:02}:{:02}", cur_h, cur_m);
                                                if ui
                                                    .list_row(
                                                        Icon::CircleDashed,
                                                        lang.tr("Heure", "Time"),
                                                              &time_str,
                                                    )
                                                    .clicked
                                                    {
                                                        page = Page::Time;
                                                    }

                                                // 10. Mode examen
                                                let exam_status = if exam_active {
                                                    lang.tr("Activé", "Active")
                                                } else {
                                                    lang.tr("Désactivé", "Off")
                                                };
                                                if ui
                                                    .list_row(
                                                        Icon::CircleDashed,
                                                        lang.tr("Mode examen", "Exam mode"),
                                                              exam_status,
                                                    )
                                                    .clicked
                                                    {
                                                        page = Page::Exam;
                                                    }

                                                    // 11. Transfert USB (DFU Flash externe)
                                                    if ui
                                                        .list_row(
                                                            Icon::CircleDashed,
                                                            lang.tr("Transfert USB", "USB Transfer"),
                                                                  "DFU",
                                                        )
                                                        .clicked
                                                        {
                                                            usb_last_bytes = None;
                                                            page = Page::UsbTransfer;
                                                        }

                                                        // 12. À propos
                                                        if ui
                                                            .list_row(
                                                                Icon::CircleDashed,
                                                                lang.tr("À propos", "About"),
                                                                      "LibreCalc",
                                                            )
                                                            .clicked
                                                            {
                                                                page = Page::About;
                                                            }

                                                            if ui
                                                                .button(lang.tr("Éteindre", "Shut down"))
                                                                .clicked
                                                            {
                                                                let _ = librecalc_abi::power_off();
                                                            }
                }

                Page::Precision => {
                    ui.text(lang.tr(
                        "Entrez une valeur entre 1 et 14 :",
                        "Enter a value between 1 and 14:",
                    ))
                    .font(Font::Body);

                    ui.text_field("1..14", &precision_input)
                    .on_change(|new_text| {
                        precision_input = new_text;
                        precision_error = false;
                    });

                    if precision_error {
                        ui.text(lang.tr(
                            "Valeur invalide : choisissez un entier de 1 à 14.",
                            "Invalid value: enter an integer from 1 to 14.",
                        ))
                        .font(Font::Small)
                        .color(danger);
                    }

                    if ui.button(lang.tr("Valider", "Confirm")).clicked {
                        match parse_precision_safe(&precision_input) {
                            Some(valid) => {
                                let _ =
                                librecalc_abi::set_setting(setting::PRECISION, valid);
                                page = Page::Main;
                            }
                            None => {
                                precision_error = true;
                            }
                        }
                    }

                    if ui.button(lang.tr("Annuler", "Cancel")).clicked {
                        precision_error = false;
                        page = Page::Main;
                    }
                }


                Page::Time => {
                    let raw_time = librecalc_abi::get_time().unwrap_or(0);
                    let h = (raw_time >> 16) & 0xFF;
                    let m = (raw_time >> 8) & 0xFF;
                    let s = raw_time & 0xFF;
                    let full_time = format!("{:02}:{:02}:{:02}", h, m, s);

                    // Carte d'affichage de l'heure actuelle
                    ui.row()
                    .background(surface)
                    .radius(10)
                    .padding(12, 8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(lang.tr("Heure actuelle", "Current time"))
                        .font(Font::BodyStrong)
                        .grow(1);
                        ui.text(&full_time).font(Font::BodyStrong).color(accent);
                    });

                    // Ligne 1 : Heures (-1h / +1h)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("- 1 h", "- 1 h")).clicked {
                                let _ = librecalc_abi::set_time((h + 23) % 24, m, 0);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("+ 1 h", "+ 1 h")).clicked {
                                let _ = librecalc_abi::set_time((h + 1) % 24, m, 0);
                            }
                        });
                    });

                    // Ligne 2 : Dizaines de minutes (-10 min / +10 min)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("- 10 min", "- 10 min")).clicked {
                                let _ = librecalc_abi::set_time(h, (m + 50) % 60, 0);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("+ 10 min", "+ 10 min")).clicked {
                                let _ = librecalc_abi::set_time(h, (m + 10) % 60, 0);
                            }
                        });
                    });

                    // Ligne 3 : Minutes (-1 min / +1 min)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("- 1 min", "- 1 min")).clicked {
                                let _ = librecalc_abi::set_time(h, (m + 59) % 60, 0);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button(lang.tr("+ 1 min", "+ 1 min")).clicked {
                                let _ = librecalc_abi::set_time(h, (m + 1) % 60, 0);
                            }
                        });
                    });

                    if ui.button(lang.tr("Retour", "Back")).clicked {
                        page = Page::Main;
                    }
                }

                Page::Exam => {
                    ui.row()
                    .background(surface)
                    .radius(10)
                    .padding(10, 8)
                    .gap(10)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.column()
                        .width(14)
                        .height(14)
                        .radius(7)
                        .background(if led_on { danger } else { secondary })
                        .show(|_| {});
                        ui.text(if exam_active {
                            lang.tr("LED Examen : Clignotement actif", "Exam LED: Blinking")
                        } else {
                            lang.tr("LED Examen : Éteinte", "Exam LED: Off")
                        })
                        .font(Font::BodyStrong)
                        .grow(1);
                    });

                    ui.text(lang.tr(
                        "Mode développement : active l'indicateur LED clignotant et le drapeau examen. Désactivable à tout moment sans câble.",
                        "Developer mode: enables blinking LED indicator and exam flag. Can be disabled anytime without a cable.",
                    ))
                    .font(Font::Small)
                    .color(secondary);

                    let toggle_label = if exam_active {
                        lang.tr("Désactiver le mode examen", "Disable exam mode")
                    } else {
                        lang.tr("Activer le mode examen (Démo)", "Enable exam mode (Demo)")
                    };

                    if ui.button(toggle_label).clicked {
                        let next = if exam_active { 0 } else { 1 };
                        let _ = librecalc_abi::set_setting(setting::EXAM_MODE, next);
                    }

                    if ui.button(lang.tr("Retour", "Back")).clicked {
                        page = Page::Main;
                    }
                }

                Page::UsbTransfer => {
                    if usb_pending || usb_active {
                        ui.row()
                        .background(surface)
                        .radius(10)
                        .padding(10, 8)
                        .gap(10)
                        .align(Align::Center)
                        .show(|ui| {
                            ui.column()
                            .width(12)
                            .height(12)
                            .radius(6)
                            .background(accent)
                            .show(|_| {});
                            ui.text(lang.tr(
                                "Mode USB DFU actif",
                                "USB DFU mode active",
                            ))
                            .font(Font::BodyStrong)
                            .grow(1);
                        });

                        ui.text("USB 0483:A291 — @ExternalFlash 0x90000000")
                        .font(Font::Small)
                        .color(accent);

                        ui.text(lang.tr(
                            "Prêt pour dfu-util (noyau, scripts, apps). Appuyez sur Retour ou Maison pour quitter.",
                                        "Ready for dfu-util (kernel, scripts, apps). Press Back or Home to exit.",
                        ))
                        .font(Font::Small)
                        .color(secondary);
                    } else {
                        ui.text(lang.tr(
                            "Expose la mémoire Flash externe (0x90000000–0x90800000) via dfu-util pour mettre à jour le noyau ou transférer des fichiers.",
                                        "Exposes external Flash (0x90000000–0x90800000) over dfu-util to update the kernel or transfer files.",
                        ))
                        .font(Font::Small)
                        .color(secondary);

                        ui.text(lang.tr(
                            "Sécurité : la Flash interne STM32H7 (0x08000000) est strictement bloquée.",
                                        "Security: internal STM32H7 Flash (0x08000000) is strictly blocked.",
                        ))
                        .font(Font::Small)
                        .color(accent);

                        if let Some(bytes) = usb_last_bytes {
                            let msg = if lang == Lang::Fr {
                                format!("Dernier transfert : {bytes} octets écrits")
                            } else {
                                format!("Last transfer: {bytes} bytes written")
                            };
                            ui.text(&msg).font(Font::BodyStrong).color(accent);
                        }

                        if ui
                            .button(lang.tr("Activer le transfert USB", "Start USB transfer"))
                            .clicked
                            {
                                usb_pending = true;
                            }

                            if ui.button(lang.tr("Retour", "Back")).clicked {
                                page = Page::Main;
                            }
                    }
                }

                Page::About => {
                    // Description de LibreCalc
                    ui.column()
                    .background(surface)
                    .radius(10)
                    .padding(12, 10)
                    .gap(4)
                    .show(|ui| {
                        ui.text("LibreCalc OS").font(Font::BodyStrong).color(accent);
                        ui.text(lang.tr(
                            "LibreCalc est un projet expérimental et indépendant de système d'exploitation pour la calculatrice NumWorks N0120.",
                            "LibreCalc is an experimental, independent operating system project for the NumWorks N0120 calculator.",
                        ))
                        .font(Font::Small)
                        .color(secondary);
                    });

                    // Bouton Contributors
                    if ui
                        .list_row(
                            Icon::CircleDashed,
                            lang.tr("Contributeurs", "Contributors"),
                                  &format!("{}", CONTRIBUTORS.len()),
                        )
                        .clicked
                        {
                            page = Page::Contributors;
                        }

                        let mut os_buf = [0u8; 32];
                        let mut abi_buf = [0u8; 32];
                        let os_ver = librecalc_abi::os_version(&mut os_buf).unwrap_or("0.1.0");
                        let abi_ver = librecalc_abi::abi_version(&mut abi_buf).unwrap_or("1.0.0");

                        let bat_raw = librecalc_abi::battery().unwrap_or(0);
                        let bat_pct = bat_raw & 0xFF;
                        let charging = (bat_raw >> 8) != 0;
                        let bat_str = if charging {
                            format!("{bat_pct}% +")
                        } else {
                            format!("{bat_pct}%")
                        };

                        let uptime_s = librecalc_abi::uptime().unwrap_or(0) / 1_000_000;
                        let uptime_str = format!("{}m {}s", uptime_s / 60, uptime_s % 60);

                        let rows = [
                            ("LibreCalc OS", os_ver),
                                                                ("ABI", abi_ver),
                                                                (lang.tr("Modèle", "Hardware"), "NumWorks N0120"),
                                                                (lang.tr("Batterie", "Battery"), &bat_str),
                                                                (lang.tr("Activité", "Uptime"), &uptime_str),
                        ];

                        for (k, v) in rows {
                            ui.row()
                            .background(surface)
                            .radius(8)
                            .padding(10, 6)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(k).font(Font::BodyStrong).grow(1);
                                ui.text(v).font(Font::Body).color(accent);
                            });
                        }

                        if ui.button(lang.tr("Retour", "Back")).clicked {
                            page = Page::Main;
                        }
                }

                Page::Contributors => {
                    for contrib in CONTRIBUTORS {
                        ui.row()
                        .background(surface)
                        .radius(10)
                        .padding(10, 8)
                        .gap(10)
                        .align(Align::Center)
                        .show(|ui| {
                            ui.image(contrib.avatar, 32, 32).radius(16);
                            ui.column().grow(1).gap(2).show(|ui| {
                                ui.text(contrib.github)
                                .font(Font::BodyStrong)
                                .color(accent);
                                ui.text(lang.tr(contrib.role_fr, contrib.role_en))
                                .font(Font::Small)
                                .color(secondary);
                            });
                        });
                    }

                    if ui.button(lang.tr("Retour", "Back")).clicked {
                        page = Page::About;
                    }
                }
            }
        });
    })
}
