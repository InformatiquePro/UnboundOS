// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, vec::Vec};
use graphite_ui::{Align, Command, Font, Ui};
use librecalc_abi::Rect;
use librecalc_math::AngleMode;

use crate::{
    constants::{COLORS, MAX_FUNCS, NAMES, PLOT_H, PLOT_W},
    drawing::fill,
    graph_grid,
    graph_math::segment_is_continuous,
    model::State,
    numbers::format_number,
    trace::curve_value,
    window::{x_to_px, y_to_px},
};

pub(crate) fn draw(ui: &mut Ui, state: &State, angle: AngleMode) {
    let theme = ui.theme;
    let mut shapes = Vec::new();
    shapes.push(fill(
        Rect {
            x: 0,
            y: 0,
            width: PLOT_W,
            height: PLOT_H,
        },
        theme.surface,
        255,
    ));
    graph_grid::draw(&mut shapes, state, theme.track, theme.secondary);
    draw_curves(&mut shapes, state, angle);
    if state.trace {
        draw_trace(&mut shapes, state, angle, theme.track, theme.text);
    }
    let info = graph_info(state, angle);
    ui.column()
        .grow(1)
        .padding(6, 4)
        .gap(4)
        .align(Align::Center)
        .show(|ui| {
            ui.row().align(Align::Center).show(|ui| {
                ui.shapes(PLOT_W, PLOT_H, shapes);
            });
            ui.text(&info).font(Font::Small).color(theme.secondary);
        });
}

fn sample(state: &State, compiled: &librecalc_math::CompiledFn, x: f64, angle: AngleMode) -> f64 {
    librecalc_math::run_f64(&state.ctx, compiled, x, 0.0, 0.0, angle)
}

fn draw_curves(shapes: &mut Vec<Command>, state: &State, angle: AngleMode) {
    for (index, function) in state.functions.iter().enumerate() {
        let Some(compiled) = function.compiled.as_ref() else {
            continue;
        };
        if function.text.trim().is_empty() || !function.visible {
            continue;
        }
        let mut previous: Option<(f64, f64, i16)> = None;
        for pixel in (0..PLOT_W).step_by(2) {
            let x = state.xmin
                + (f64::from(pixel) + 1.0) * (state.xmax - state.xmin) / f64::from(PLOT_W);
            if function.domain.is_some_and(|(min, max)| x < min || x > max) {
                previous = None;
                continue;
            }
            let y = sample(state, compiled, x, angle);
            let point = visible_y(y, state).map(|py| (x, y, py));
            if let (Some((previous_x, previous_y, from)), Some((_, current_y, to))) =
                (previous, point)
            {
                let middle = sample(state, compiled, (previous_x + x) / 2.0, angle);
                if segment_is_continuous(previous_y, middle, current_y, state.ymax - state.ymin) {
                    let (top, height) = if from <= to {
                        (from, to - from + 1)
                    } else {
                        (to, from - to + 1)
                    };
                    shapes.push(fill(
                        Rect {
                            x: pixel,
                            y: top,
                            width: 2,
                            height,
                        },
                        COLORS[index],
                        255,
                    ));
                } else {
                    draw_point(shapes, pixel, to, COLORS[index]);
                }
            } else if let Some((_, _, to)) = point {
                draw_point(shapes, pixel, to, COLORS[index]);
            }
            previous = point;
        }
    }
}

fn visible_y(y: f64, state: &State) -> Option<i16> {
    if !y.is_finite() {
        return None;
    }
    let pixel = y_to_px(y, state);
    (-PLOT_H..PLOT_H * 2).contains(&pixel).then_some(pixel)
}

fn draw_point(shapes: &mut Vec<Command>, x: i16, y: i16, color: u16) {
    shapes.push(fill(
        Rect {
            x,
            y,
            width: 2,
            height: 2,
        },
        color,
        255,
    ));
}

fn draw_trace(shapes: &mut Vec<Command>, state: &State, angle: AngleMode, grid: u16, ink: u16) {
    let x = x_to_px(state.trace_x, state).clamp(0, PLOT_W - 1);
    let y_value = if state.trace_follow {
        curve_value(state, state.trace_function, angle).unwrap_or(state.trace_y)
    } else {
        state.trace_y
    };
    let y = y_to_px(y_value, state);
    shapes.push(fill(
        Rect {
            x,
            y: 0,
            width: 1,
            height: PLOT_H,
        },
        grid,
        255,
    ));
    shapes.push(fill(
        Rect {
            x: 0,
            y: y.clamp(-2, PLOT_H + 2),
            width: PLOT_W,
            height: 1,
        },
        grid,
        255,
    ));
    if (-4..PLOT_H + 4).contains(&y) {
        shapes.push(fill(
            Rect {
                x: x - 3,
                y,
                width: 7,
                height: 1,
            },
            ink,
            255,
        ));
        shapes.push(fill(
            Rect {
                x,
                y: y - 3,
                width: 1,
                height: 7,
            },
            ink,
            255,
        ));
    }
}

fn graph_info(state: &State, angle: AngleMode) -> alloc::string::String {
    if state.trace_follow {
        let index = state.trace_function.min(MAX_FUNCS - 1);
        return match curve_value(state, state.trace_function, angle) {
            Some(value) => format!(
                "{}({}) = {}",
                NAMES[index],
                format_number(state.trace_x),
                format_number(value)
            ),
            None => format!("{}({}) = -", NAMES[index], format_number(state.trace_x)),
        };
    }
    if state.trace {
        return format!(
            "x = {}    y = {}",
            format_number(state.trace_x),
            format_number(state.trace_y)
        );
    }
    format!(
        "x: {} .. {}    y: {} .. {}",
        format_number(state.xmin),
        format_number(state.xmax),
        format_number(state.ymin),
        format_number(state.ymax)
    )
}
