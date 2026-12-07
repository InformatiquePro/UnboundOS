// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::ToString;
use alloc::vec::Vec;
use graphite_ui::{Align, Font, Icon};
use librecalc_abi::{AppHeader, Key, Lang, USER_APP_FLASH, setting};

mod strings;

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::Settings, graphite_ui::color::SKY_500),
    EXAM
);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Page {
    Main,
    Precision,
    Time,
    Exam,
    Apps,
    About,
    Contributors,
}

fn installed_user_app() -> Option<&'static AppHeader> {
    let mut headers = [0; 64];
    let count = librecalc_abi::apps(&mut headers).unwrap_or(0) as usize;
    let apps: Vec<&'static AppHeader> = headers[..count.min(headers.len())]
        .iter()
        .map(|&address| unsafe { &*(address as *const AppHeader) })
        .collect();
    apps.into_iter()
        .find(|app| app.address() == USER_APP_FLASH)
}

fn read_u32(key: u32, default: u32) -> u32 {
    librecalc_abi::setting(key).unwrap_or(default)
}

fn get_precision() -> u32 {
    let raw = read_u32(setting::PRECISION, 10);
    if (1..=14).contains(&raw) { raw } else { 10 }
}

fn get_brightness() -> i16 {
    let raw = read_u32(setting::BRIGHTNESS, 8);
    if raw == 0 { 8 } else { (raw.min(15)) as i16 }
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
    role: &'static str,
    avatar: &'static [u8],
}

const CONTRIBUTORS: &[Contributor] = &[
    Contributor {
        github: "@InformatiquePro",
        role: "Createur de UnboundOS",
        avatar: include_bytes!("img/ipro.rgb565"),
    },
    Contributor {
        github: "@andr3i1010",
        role: "Créateur de LibreCalc",
        avatar: include_bytes!("img/andr3i1010.rgb565"),
    },
];

fn main() -> u32 {
    let mut page = Page::Main;
    let mut precision_input = format!("{}", get_precision());
    let mut precision_error = false;
    let mut confirm_exam = false;
    let mut confirm_delete = false;
    let mut delete_error = false;
    let user_app = installed_user_app();

    graphite_ui::run(|ui| {
        let lang = Lang::current();
        let s = lang.pick(&strings::STRINGS);

        // Quitte l'application sur pression de la touche Home
        if page == Page::Main && ui.take(Key::Back) {
            let _ = librecalc_abi::exit(0);
        }

        if page != Page::Main && ui.take(Key::Back) {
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
            Page::Main => s.title,
            Page::Precision => s.precision_title,
            Page::Time => s.set_time,
            Page::Exam => s.exam_mode,
            Page::Apps => s.app_manager,
            Page::About => s.about,
            Page::Contributors => s.contributors,
        };
        ui.status_bar(title);

        let surface = ui.theme.surface;
        let secondary = ui.theme.secondary;
        let accent = ui.theme.accent;
        let danger = 0xF800u16;

        ui.column().scroll().grow(1).padding(10, 6).gap(6).show(|ui| {
            match page {
                Page::Main => {
                    // 1. Unité d'angle
                    let angle_opts = [
                        s.radians,
                                                                s.degrees,
                                                                s.gradians,
                    ];
                    let angle_idx = (read_u32(setting::ANGLE_UNIT, 0) as usize) % angle_opts.len();
                    if ui
                        .list_row(
                            Icon::CircleDashed,
                            s.angle_unit,
                                  angle_opts[angle_idx],
                        )
                        .clicked
                        {
                            let next = (angle_idx + 1) % angle_opts.len();
                            let _ = librecalc_abi::set_setting(setting::ANGLE_UNIT, next as u32);
                        }

                        // 2. Format de résultat
                        let fmt_opts = [
                            s.decimal,
                                                                s.scientific,
                                                                s.engineering,
                        ];
                        let fmt_idx = (read_u32(setting::DISPLAY_MODE, 0) as usize) % fmt_opts.len();
                        if ui
                            .list_row(
                                Icon::CircleDashed,
                                s.result_format,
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
                                    s.precision,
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
                                    s.natural,
                                                                s.linear,
                                ];
                                let input_idx =
                                (read_u32(setting::INPUT_FORMAT, 0) as usize) % input_opts.len();
                                if ui
                                    .list_row(
                                        Icon::CircleDashed,
                                        s.input_format,
                                              input_opts[input_idx],
                                    )
                                    .clicked
                                    {
                                        let next = (input_idx + 1) % input_opts.len();
                                        let _ = librecalc_abi::set_setting(setting::INPUT_FORMAT, next as u32);
                                    }

                                    // 5. Forme complexe
                                    let cplx_opts = [
                                        s.real,
                                                                s.cartesian,
                                                                s.polar,
                                    ];
                                    let cplx_idx =
                                    (read_u32(setting::COMPLEX_FORMAT, 0) as usize) % cplx_opts.len();
                                    if ui
                                        .list_row(
                                            Icon::CircleDashed,
                                            s.complex_format,
                                                  cplx_opts[cplx_idx],
                                        )
                                        .clicked
                                        {
                                            let next = (cplx_idx + 1) % cplx_opts.len();
                                            let _ = librecalc_abi::set_setting(setting::COMPLEX_FORMAT, next as u32);
                                        }

                                        // 6. Thème clair / sombre
                                        let light = librecalc_abi::setting(setting::THEME) == Ok(1);
                                        ui.toggle(s.light_theme, light)
                                        .on_change(|light| {
                                            let _ = librecalc_abi::set_setting(setting::THEME, light.into());
                                        });

                                        // 7. Luminosité (Slider)
                                        let bright = get_brightness();
                                        ui.slider(s.brightness, bright, 15)
                                        .on_change(|new_val| {
                                            let clamped = new_val.clamp(1, 15) as u32;
                                            let _ = librecalc_abi::set_setting(setting::BRIGHTNESS, clamped);
                                        });

                                        // 8. Police Python
                                        let py_opts = [s.large, s.small];
                                        let py_idx = (read_u32(setting::PYTHON_FONT, 0) as usize) % py_opts.len();
                                        if ui
                                            .list_row(
                                                Icon::CircleDashed,
                                                s.python_font,
                                                      py_opts[py_idx],
                                            )
                                            .clicked
                                            {
                                                let next = (py_idx + 1) % py_opts.len();
                                                let _ = librecalc_abi::set_setting(setting::PYTHON_FONT, next as u32);
                                            }

                                            // 9. Langue
                                            if ui
                                                .list_row(Icon::CircleDashed, s.language, lang.native_name())
                                                .clicked
                                            {
                                                let _ = lang.next().save();
                                            }

                                                // Heure (RTC)
                                                let raw_time = librecalc_abi::get_time().unwrap_or(0);
                                                let cur_h = (raw_time >> 16) & 0xFF;
                                                let cur_m = (raw_time >> 8) & 0xFF;
                                                let time_str = format!("{:02}:{:02}", cur_h, cur_m);
                                                if ui
                                                    .list_row(
                                                        Icon::CircleDashed,
                                                        s.time,
                                                              &time_str,
                                                    )
                                                    .clicked
                                                    {
                                                        page = Page::Time;
                                                    }

                                                // 10. Mode examen
                                                let exam_status = if exam_active {
                                                    s.exam_on
                                                } else {
                                                    s.exam_off
                                                };
                                        if ui
                                            .list_row(
                                                Icon::CircleDashed,
                                                s.exam_mode,
                                                              exam_status,
                                                    )
                                                    .clicked
                                                    {
                                                        page = Page::Exam;
                                                    }

                                                    if ui
                                                        .list_row(
                                                            Icon::CircleDashed,
                                                            s.app_manager,
                                                            s.manage,
                                                        )
                                                        .clicked
                                                    {
                                                        delete_error = false;
                                                        page = Page::Apps;
                                                    }

                                                    // 11. À propos
                                                        if ui
                                                            .list_row(
                                                                Icon::CircleDashed,
                                                                s.about,
                                                                      "UnboundOS",
                                                            )
                                                            .clicked
                                                            {
                                                                page = Page::About;
                                                            }

                                                            if ui
                                                                .button(s.power_off)
                                                                .clicked
                                                            {
                                                                let _ = librecalc_abi::power_off();
                                                            }
                }

                Page::Precision => {
                    ui.text(s.precision_prompt)
                    .font(Font::Body);

                    ui.text_field("1..14", &precision_input)
                    .on_change(|new_text| {
                        precision_input = new_text;
                        precision_error = false;
                    });

                    if precision_error {
                        ui.text(s.precision_invalid)
                        .font(Font::Small)
                        .color(danger);
                    }

                    if ui.button(s.confirm).clicked {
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

                    if ui.button(s.cancel).clicked {
                        precision_error = false;
                        page = Page::Main;
                    }
                }


                Page::Time => {
                    let raw_time = librecalc_abi::get_time().unwrap_or(0);
                    let h = (raw_time >> 16) & 0xFF;
                    let m = (raw_time >> 8) & 0xFF;
                    let sec = raw_time & 0xFF;
                    let full_time = format!("{:02}:{:02}:{:02}", h, m, sec);

                    // Carte d'affichage de l'heure actuelle
                    ui.row()
                    .background(surface)
                    .radius(10)
                    .padding(12, 8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(s.current_time)
                        .font(Font::BodyStrong)
                        .grow(1);
                        ui.text(&full_time).font(Font::BodyStrong).color(accent);
                    });

                    // Ajuste l'heure de `delta` minutes en propageant la retenue
                    // (12:55 + 10 min doit donner 13:05, pas 12:05).
                    let shift = |delta: i32| {
                        let total =
                            (h as i32 * 60 + m as i32 + delta).rem_euclid(24 * 60);
                        let _ = librecalc_abi::set_time(
                            (total / 60) as u32,
                            (total % 60) as u32,
                            0,
                        );
                    };

                    // Ligne 1 : Heures (-1h / +1h)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button("- 1 h").clicked {
                                shift(-60);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button("+ 1 h").clicked {
                                shift(60);
                            }
                        });
                    });

                    // Ligne 2 : Dizaines de minutes (-10 min / +10 min)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button("- 10 min").clicked {
                                shift(-10);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button("+ 10 min").clicked {
                                shift(10);
                            }
                        });
                    });

                    // Ligne 3 : Minutes (-1 min / +1 min)
                    ui.row().gap(6).show(|ui| {
                        ui.column().grow(1).show(|ui| {
                            if ui.button("- 1 min").clicked {
                                shift(-1);
                            }
                        });
                        ui.column().grow(1).show(|ui| {
                            if ui.button("+ 1 min").clicked {
                                shift(1);
                            }
                        });
                    });

                    if ui.button(s.back).clicked {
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
                            s.exam_led_on
                        } else {
                            s.exam_led_off
                        })
                        .font(Font::BodyStrong)
                        .grow(1);
                    });

                    ui.text(if exam_active {
                        s.exam_leave_hint
                    } else {
                        s.exam_enter_hint
                    })
                    .font(Font::Small)
                    .color(secondary);

                    if !exam_active
                        && ui
                        .button(s.enable_exam)
                        .clicked
                        {
                            confirm_exam = true;
                        }

                        #[cfg(feature = "dev")]
                        if exam_active
                            && ui
                            .button("Quitter le mode examen (Dev)")
                            .clicked
                            {
                                let _ = librecalc_abi::leave_exam();
                            }

                            if ui.button(s.back).clicked {
                                page = Page::Main;
                            }
                }

                Page::Apps => {
                    if let Some(app) = user_app {
                        let icon = app.icon();
                        let (color, icon) =
                            ((icon >> 16) as u16, Icon::ALL.get(icon as usize & 0xFFFF));
                        ui.row()
                            .background(surface)
                            .radius(10)
                            .padding(10, 8)
                            .gap(10)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.column()
                                    .background(color)
                                    .radius(10)
                                    .padding(8, 8)
                                    .show(|ui| {
                                        ui.icon(*icon.unwrap_or(&Icon::CircleDashed))
                                            .size(24)
                                            .color(0xFFFF);
                                    });
                                ui.column().grow(1).gap(2).show(|ui| {
                                    ui.text(app.name_in(lang)).font(Font::BodyStrong);
                                    ui.text(s.user_app).font(Font::Small).color(secondary);
                                });
                            });

                        if ui.button(s.delete_app).clicked {
                            delete_error = false;
                            confirm_delete = true;
                        }
                    } else {
                        ui.text(s.no_apps).font(Font::Body).color(secondary);
                    }

                    if delete_error {
                        ui.text(s.delete_app_error).font(Font::Small).color(danger);
                    }

                    if ui.button(s.back).clicked {
                        page = Page::Main;
                    }
                }

                Page::About => {
                    // Bouton Contributors
                    if ui
                        .list_row(
                            Icon::CircleDashed,
                            s.contributors,
                                  &format!("{}", CONTRIBUTORS.len()),
                        )
                        .clicked
                        {
                            page = Page::Contributors;
                        }

                        let mut os_buf = [0u8; 32];
                        let mut abi_buf = [0u8; 32];
                        let os_ver = librecalc_abi::os_version(&mut os_buf).unwrap_or("Alpha1-Release");
                        let abi_ver = librecalc_abi::abi_version(&mut abi_buf).unwrap_or("1.1_Unbound");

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
                                                                ("UnboundOS", os_ver),
                                                                ("UnboundOS_APPS_ABI", abi_ver),
                                                                ("APPS_GEN_PACK_VER", "Alpha1.1"),
                                                                (s.hardware, "NumWorks N0120"),
                                                                (s.battery, &bat_str),
                                                                (s.uptime, &uptime_str),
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

                        if ui.button(s.back).clicked {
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
                                ui.text(contrib.role)
                                .font(Font::Small)
                                .color(secondary);
                            });
                        });
                    }

                    if ui.button(s.back).clicked {
                        page = Page::About;
                    }
                }
            }
        });

        if confirm_exam {
            let message = s.exam_confirm_message;
            let buttons = [s.cancel, s.enable];
            ui.dialog(
                s.exam_confirm_title,
                message,
                &buttons,
            )
            .on_change(|picked| {
                confirm_exam = false;
                if picked == 1 {
                    let _ = librecalc_abi::enter_exam();
                }
            });
        }

        if confirm_delete {
            let buttons = [s.cancel, s.delete_app];
            ui.dialog(s.delete_app_confirm_title, s.delete_app_confirm_message, &buttons)
                .on_change(|picked| {
                    confirm_delete = false;
                    if picked == 1 {
                        if librecalc_abi::delete_user_app().is_ok() {
                            let _ = librecalc_abi::exit(0);
                        } else {
                            delete_error = true;
                        }
                    }
                });
        }
    })
}
