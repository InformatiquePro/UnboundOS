// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec::Vec;
use graphite_ui::{Command, Font, text_size};
use librecalc_abi::Rect;

use crate::{
    constants::{PLOT_H, PLOT_W},
    drawing::{fill, text_command},
    graph_math::nice_step,
    model::State,
    numbers::{abs, format_number},
    window::{x_to_px, y_to_px},
};

pub(crate) fn draw(shapes: &mut Vec<Command>, state: &State, grid: u16, axis: u16) {
    let x_axis_visible = state.ymin <= 0.0 && 0.0 <= state.ymax;
    let y_axis_visible = state.xmin <= 0.0 && 0.0 <= state.xmax;
    let x_step = nice_step((state.xmax - state.xmin) / 8.0);
    let y_step = nice_step((state.ymax - state.ymin) / 5.0);
    draw_vertical(shapes, state, x_step, x_axis_visible, grid, axis);
    draw_horizontal(shapes, state, y_step, y_axis_visible, grid, axis);
    if x_axis_visible {
        shapes.push(fill(
            Rect {
                x: 0,
                y: y_to_px(0.0, state),
                width: PLOT_W,
                height: 1,
            },
            axis,
            255,
        ));
    }
    if y_axis_visible {
        shapes.push(fill(
            Rect {
                x: x_to_px(0.0, state),
                y: 0,
                width: 1,
                height: PLOT_H,
            },
            axis,
            255,
        ));
    }
}

fn draw_vertical(
    shapes: &mut Vec<Command>,
    state: &State,
    step: f64,
    x_axis_visible: bool,
    grid: u16,
    label_color: u16,
) {
    let mut tick = (state.xmin / step) as i64 as f64 * step;
    if tick < state.xmin {
        tick += step;
    }
    for _ in 0..64 {
        if tick > state.xmax {
            break;
        }
        let pixel = x_to_px(tick, state);
        shapes.push(fill(
            Rect {
                x: pixel,
                y: 0,
                width: 1,
                height: PLOT_H,
            },
            grid,
            255,
        ));
        if abs(tick) > step * 1e-6 {
            let label = format_number(tick);
            let size = text_size(&label, Font::Small);
            let x = (pixel - size.width / 2).clamp(0, (PLOT_W - size.width).max(0));
            let y = if x_axis_visible {
                (y_to_px(0.0, state) + 2).clamp(0, (PLOT_H - size.height).max(0))
            } else {
                (PLOT_H - size.height - 1).max(0)
            };
            shapes.push(text_command(x, y, &label, Font::Small, label_color));
        }
        tick += step;
    }
}

fn draw_horizontal(
    shapes: &mut Vec<Command>,
    state: &State,
    step: f64,
    y_axis_visible: bool,
    grid: u16,
    label_color: u16,
) {
    let mut tick = (state.ymin / step) as i64 as f64 * step;
    if tick < state.ymin {
        tick += step;
    }
    for _ in 0..64 {
        if tick > state.ymax {
            break;
        }
        let pixel = y_to_px(tick, state);
        shapes.push(fill(
            Rect {
                x: 0,
                y: pixel,
                width: PLOT_W,
                height: 1,
            },
            grid,
            255,
        ));
        if abs(tick) > step * 1e-6 {
            let label = format_number(tick);
            let size = text_size(&label, Font::Small);
            let x = if y_axis_visible {
                (x_to_px(0.0, state) + 2).clamp(0, (PLOT_W - size.width).max(0))
            } else {
                2
            };
            let y = (pixel - size.height / 2).clamp(0, (PLOT_H - size.height).max(0));
            shapes.push(text_command(x, y, &label, Font::Small, label_color));
        }
        tick += step;
    }
}
