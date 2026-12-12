// SPDX-License-Identifier: GPL-3.0-only

use crate::{
    constants::{PLOT_H, PLOT_W},
    graph_math::{x_to_pixel, y_to_pixel},
    model::State,
};

pub(crate) fn reset(state: &mut State) {
    state.xmin = -5.0;
    state.xmax = 5.0;
    state.ymin = -2.5;
    state.ymax = 2.5;
}

pub(crate) fn zoom(state: &mut State, factor: f64) {
    if !factor.is_finite() || factor <= 0.0 {
        return;
    }
    let cx = (state.xmin + state.xmax) / 2.0;
    let cy = (state.ymin + state.ymax) / 2.0;
    let half_width = (state.xmax - state.xmin) / 2.0 * factor;
    let half_height = (state.ymax - state.ymin) / 2.0 * factor;
    if (1e-6..=1e12).contains(&half_width) {
        state.xmin = cx - half_width;
        state.xmax = cx + half_width;
    }
    if (1e-6..=1e12).contains(&half_height) {
        state.ymin = cy - half_height;
        state.ymax = cy + half_height;
    }
}

pub(crate) fn x_to_px(x: f64, state: &State) -> i16 {
    x_to_pixel(x, state.xmin, state.xmax, PLOT_W)
}

pub(crate) fn y_to_px(y: f64, state: &State) -> i16 {
    y_to_pixel(y, state.ymin, state.ymax, PLOT_H)
}
