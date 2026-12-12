// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    constants::{PLOT_H, PLOT_W},
    evaluation,
    graph_math::{x_to_pixel, y_to_pixel},
    model::State,
    numbers::abs,
    table::last_n,
};

pub(crate) fn zoom(state: &mut State, factor: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let cx = (state.xmin + state.xmax) / 2.0;
    let cy = (state.ymin + state.ymax) / 2.0;
    let width = (state.xmax - state.xmin) * factor / 2.0;
    let height = (state.ymax - state.ymin) * factor / 2.0;
    if (1e-6..1e9).contains(&width) {
        state.xmin = cx - width;
        state.xmax = cx + width;
    }
    if (1e-6..1e9).contains(&height) {
        state.ymin = cy - height;
        state.ymax = cy + height;
    }
}

pub(crate) fn auto_bounds(state: &mut State) {
    state.xmin = f64::from(state.table_start);
    state.xmax = f64::from(last_n(state));
    if state.xmax <= state.xmin {
        state.xmax = state.xmin + 1.0;
    }
    let mut ymin = f64::MAX;
    let mut ymax = -f64::MAX;
    let mut found = false;
    let last = last_n(state);
    for (index, sequence) in state.sequences.iter().enumerate() {
        if !sequence.visible || !sequence.valid {
            continue;
        }
        evaluation::visit(state, index, state.table_start, last, |_, value| {
            if value.is_finite() {
                ymin = ymin.min(value);
                ymax = ymax.max(value);
                found = true;
            }
        });
    }
    if found && ymin.is_finite() && ymax.is_finite() && ymax >= ymin {
        let span = ymax - ymin;
        let padding = if span.is_finite() && span > 1e-9 {
            span * 0.12
        } else {
            (abs(ymin) * 0.12).max(1.0)
        };
        if padding.is_finite() && (ymin - padding).is_finite() && (ymax + padding).is_finite() {
            state.ymin = ymin - padding;
            state.ymax = ymax + padding;
            return;
        }
    }
    state.ymin = -5.0;
    state.ymax = 5.0;
}

pub(crate) fn reset(state: &mut State) {
    state.graph_auto = true;
    auto_bounds(state);
}

pub(crate) fn x_to_px(x: f64, state: &State) -> i16 {
    x_to_pixel(x, state.xmin, state.xmax, PLOT_W)
}

pub(crate) fn y_to_px(y: f64, state: &State) -> i16 {
    y_to_pixel(y, state.ymin, state.ymax, PLOT_H)
}
