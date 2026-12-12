// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, vec::Vec};
use graphite_ui::{Align, Command, Font, Ui};
use librecalc_abi::Rect;

use crate::{
    constants::{COLORS, MAX_SEQUENCES, PLOT_H, PLOT_W},
    drawing::fill,
    evaluation, graph_grid,
    graph_math::{ceil_i32, floor_i32},
    model::State,
    numbers::format_number,
    sequence_names::name,
    strings,
    window::{x_to_px, y_to_px},
};

pub(crate) fn draw(ui: &mut Ui, state: &State, strings: &strings::Strings) {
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
    draw_sequences(&mut shapes, state);
    if state.trace {
        draw_trace(&mut shapes, state, theme.accent);
    }
    let info = graph_info(state);
    ui.column()
        .grow(1)
        .padding(6, 4)
        .gap(4)
        .align(Align::Center)
        .show(|ui| {
            ui.row().align(Align::Center).show(|ui| {
                ui.shapes(PLOT_W, PLOT_H, shapes);
            });
            if state.sequences.is_empty() {
                ui.text(strings.no_values)
                    .font(Font::Small)
                    .color(theme.secondary);
            } else {
                ui.text(&info).font(Font::Small).color(theme.secondary);
                draw_legend(ui, state);
            }
        });
}

fn visible_point(state: &State, n: i32, value: f64) -> Option<(i16, i16)> {
    if !value.is_finite() {
        return None;
    }
    let x = x_to_px(f64::from(n), state);
    let y = y_to_px(value, state);
    (-PLOT_H..PLOT_H * 2).contains(&y).then_some((x, y))
}

fn draw_sequences(shapes: &mut Vec<Command>, state: &State) {
    let first = ceil_i32(state.xmin);
    let last = floor_i32(state.xmax);
    for (index, sequence) in state.sequences.iter().enumerate() {
        if !sequence.visible || !sequence.valid {
            continue;
        }
        let mut previous: Option<(i16, i16)> = None;
        let mut last_pixel: Option<i16> = None;
        evaluation::visit(state, index, first, last, |n, value| {
            let point = visible_point(state, n, value);
            let Some(point) = point else {
                previous = None;
                return;
            };
            if last_pixel == Some(point.0) {
                previous = Some(point);
                return;
            }
            if let Some(from) = previous
                && (from.1 - point.1).abs() <= PLOT_H
            {
                draw_segment(shapes, from, point, COLORS[index]);
            }
            shapes.push(fill(
                Rect {
                    x: point.0 - 2,
                    y: point.1 - 2,
                    width: 5,
                    height: 5,
                },
                COLORS[index],
                255,
            ));
            previous = Some(point);
            last_pixel = Some(point.0);
        });
    }
}

fn draw_segment(shapes: &mut Vec<Command>, from: (i16, i16), to: (i16, i16), color: u16) {
    shapes.push(fill(
        Rect {
            x: from.0.min(to.0),
            y: to.1 - 1,
            width: (from.0 - to.0).abs() + 3,
            height: 3,
        },
        color,
        255,
    ));
    if from.1 != to.1 {
        shapes.push(fill(
            Rect {
                x: to.0 - 1,
                y: from.1.min(to.1),
                width: 3,
                height: (from.1 - to.1).abs() + 1,
            },
            color,
            255,
        ));
    }
}

fn draw_trace(shapes: &mut Vec<Command>, state: &State, accent: u16) {
    let value = evaluation::value(state, state.trace_sequence, state.trace_n);
    let Some((x, y)) = visible_point(state, state.trace_n, value) else {
        return;
    };
    shapes.push(fill(
        Rect {
            x,
            y: 0,
            width: 1,
            height: PLOT_H,
        },
        accent,
        160,
    ));
    shapes.push(fill(
        Rect {
            x: 0,
            y,
            width: PLOT_W,
            height: 1,
        },
        accent,
        160,
    ));
    shapes.push(fill(
        Rect {
            x: x - 4,
            y: y - 4,
            width: 9,
            height: 9,
        },
        COLORS[state.trace_sequence.min(MAX_SEQUENCES - 1)],
        255,
    ));
}

fn graph_info(state: &State) -> alloc::string::String {
    if state.trace {
        let value = evaluation::value(state, state.trace_sequence, state.trace_n);
        format!(
            "{}{} = {}",
            name(state.trace_sequence),
            state.trace_n,
            format_number(value)
        )
    } else {
        format!(
            "n: {} .. {}    y: {} .. {}",
            format_number(state.xmin),
            format_number(state.xmax),
            format_number(state.ymin),
            format_number(state.ymax)
        )
    }
}

fn draw_legend(ui: &mut Ui, state: &State) {
    let theme = ui.theme;
    ui.row().gap(9).align(Align::Center).show(|ui| {
        for (index, sequence) in state.sequences.iter().enumerate() {
            if !sequence.visible || !sequence.valid {
                continue;
            }
            ui.row().gap(3).align(Align::Center).show(|ui| {
                ui.column()
                    .width(8)
                    .height(8)
                    .radius(4)
                    .background(COLORS[index])
                    .show(|_| {});
                ui.text(name(index)).font(Font::SmallStrong).color(
                    if state.trace && state.trace_sequence == index {
                        theme.accent
                    } else {
                        theme.text
                    },
                );
            });
        }
    });
}
