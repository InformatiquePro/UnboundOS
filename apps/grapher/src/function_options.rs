// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};
use graphite_ui::{Align, Font, Ui};
use librecalc_abi::Key;

use crate::{
    constants::{MAX_FUNCS, NAMES},
    drawing::angle_mode,
    modals::is_numeric_character,
    model::{Modal, State, Tab},
    numbers::{format_number, normalize_domain, parse_number},
    strings,
    trace::{curve_value, ensure_visible},
};

fn apply_bound(domain: &mut Option<(f64, f64)>, row: usize, text: &str) {
    let Some(value) = parse_number(text) else {
        return;
    };
    if let Some((min, max)) = domain {
        if row == 2 {
            *min = value;
        } else if row == 3 {
            *max = value;
        }
    }
}

fn bound_string(domain: Option<(f64, f64)>, row: usize) -> String {
    match domain {
        Some((min, _)) if row == 2 => format_number(min),
        Some((_, max)) if row == 3 => format_number(max),
        _ => String::new(),
    }
}

pub(crate) fn draw(
    ui: &mut Ui,
    state: &mut State,
    strings: &strings::Strings,
    function: usize,
    mut row: usize,
    mut buffer: String,
) {
    let Some(current) = state.functions.get(function) else {
        return;
    };
    let theme = ui.theme;
    let mut visible = current.visible;
    let mut domain = current.domain;
    let window = (state.xmin, state.xmax);
    row = row.min(4);
    let mut close = false;
    let mut follow = false;
    ui.overlay(Align::Center)
        .width(270)
        .background(theme.surface)
        .radius(14)
        .padding(12, 10)
        .gap(4)
        .show(|ui| {
            close = ui.take(Key::Back);
            let confirm = ui.take(Key::OK) || ui.take(Key::EXE);
            let previous = ui.take(Key::Up) || ui.take(Key::Left);
            let next = ui.take(Key::Down) || ui.take(Key::Right);
            if ui.take(Key::Backspace) {
                buffer.pop();
            }
            while let Some(character) = ui.typed() {
                if domain.is_some()
                    && matches!(row, 2 | 3)
                    && is_numeric_character(character)
                    && buffer.len() < 20
                {
                    buffer.push(character);
                }
            }
            if previous || next {
                apply_bound(&mut domain, row, &buffer);
                row = if previous {
                    row.saturating_sub(1)
                } else {
                    (row + 1).min(4)
                };
                buffer = bound_string(domain, row);
            }
            if confirm {
                match row {
                    0 => visible = !visible,
                    1 => domain = domain.is_none().then_some(window),
                    2 | 3 => {
                        if domain.is_none() {
                            domain = Some(window);
                            buffer = bound_string(domain, row);
                        } else {
                            apply_bound(&mut domain, row, &buffer);
                        }
                    }
                    4 => follow = true,
                    _ => {}
                }
            }
            draw_rows(ui, strings, function, row, &buffer, visible, domain);
        });
    apply_bound(&mut domain, row, &buffer);
    normalize_domain(&mut domain);
    if let Some(current) = state.functions.get_mut(function) {
        current.visible = visible;
        current.domain = domain;
    }
    if follow && start_follow(state, function) {
        return;
    }
    if !close {
        state.modal = Modal::FunctionOptions {
            function,
            row,
            buffer,
        };
    }
}

fn draw_rows(
    ui: &mut Ui,
    strings: &strings::Strings,
    function: usize,
    row: usize,
    buffer: &str,
    visible: bool,
    domain: Option<(f64, f64)>,
) {
    let theme = ui.theme;
    ui.text(&format!(
        "{}(x) - {}",
        NAMES[function.min(MAX_FUNCS - 1)],
        strings.options
    ))
    .font(Font::TitleStrong);
    let labels = [
        strings.show_graph,
        strings.auto_domain,
        "Xmin",
        "Xmax",
        strings.follow,
    ];
    for (index, label) in labels.iter().enumerate() {
        let active = index == row;
        let value = match index {
            0 => String::from(if visible { strings.yes } else { strings.no }),
            1 => String::from(if domain.is_none() {
                strings.yes
            } else {
                strings.no
            }),
            2 if domain.is_none() => String::from("-∞"),
            3 if domain.is_none() => String::from("+∞"),
            2 | 3 if active => format!("{buffer}|"),
            2 => domain.map_or_else(String::new, |(min, _)| format_number(min)),
            3 => domain.map_or_else(String::new, |(_, max)| format_number(max)),
            _ => String::new(),
        };
        ui.row()
            .background(if active { theme.track } else { theme.surface })
            .radius(8)
            .padding(8, 4)
            .gap(8)
            .align(Align::Center)
            .show(|ui| {
                ui.text(label)
                    .font(Font::SmallStrong)
                    .color(theme.secondary)
                    .grow(1);
                ui.text(&value).font(Font::BodyStrong).color(if active {
                    theme.accent
                } else {
                    theme.text
                });
            });
    }
}

fn start_follow(state: &mut State, function: usize) -> bool {
    let valid = state
        .functions
        .get(function)
        .is_some_and(|item| item.valid && !item.text.trim().is_empty());
    if !valid {
        return false;
    }
    state.functions[function].visible = true;
    state.tab = Tab::Graph;
    state.trace = true;
    state.trace_follow = true;
    state.trace_function = function;
    let domain = state.functions[function].domain;
    let mut x = if state.xmin < 0.0 && 0.0 < state.xmax {
        0.0
    } else {
        (state.xmin + state.xmax) / 2.0
    };
    if let Some((min, max)) = domain
        && (x < min || x > max)
    {
        x = (min + max) / 2.0;
    }
    state.trace_x = x;
    state.trace_y = curve_value(state, function, angle_mode()).unwrap_or(0.0);
    ensure_visible(state);
    true
}
