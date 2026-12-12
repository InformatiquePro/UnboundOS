// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::Ui;
use librecalc_abi::Key;
use librecalc_math::AngleMode;

use crate::{
    constants::{PLOT_H, PLOT_W},
    model::State,
    numbers::abs,
};

pub(crate) fn curve_value(state: &State, index: usize, angle: AngleMode) -> Option<f64> {
    let function = state.functions.get(index)?;
    if !function.visible {
        return None;
    }
    if let Some((min, max)) = function.domain
        && (state.trace_x < min || state.trace_x > max)
    {
        return None;
    }
    let compiled = function.compiled.as_ref()?;
    let value = librecalc_math::run_f64(&state.ctx, compiled, state.trace_x, 0.0, 0.0, angle);
    value.is_finite().then_some(value)
}

fn nearest_curve(state: &State, angle: AngleMode) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, function) in state.functions.iter().enumerate() {
        if !function.valid || function.text.trim().is_empty() {
            continue;
        }
        if let Some(value) = curve_value(state, index, angle) {
            let distance = abs(value - state.trace_y);
            if best.is_none_or(|(_, best_distance)| distance < best_distance) {
                best = Some((index, distance));
            }
        }
    }
    best.map(|(index, _)| index)
}

pub(crate) fn ensure_visible(state: &mut State) {
    let margin_x = (state.xmax - state.xmin) * 0.15;
    let margin_y = (state.ymax - state.ymin) * 0.15;
    let shift_x = if state.trace_x < state.xmin + margin_x {
        state.trace_x - (state.xmin + margin_x)
    } else if state.trace_x > state.xmax - margin_x {
        state.trace_x - (state.xmax - margin_x)
    } else {
        0.0
    };
    if shift_x != 0.0 {
        state.xmin += shift_x;
        state.xmax += shift_x;
    }

    let max_shift = (state.ymax - state.ymin) * 0.5;
    let shift_y = if state.trace_y < state.ymin + margin_y {
        state.trace_y - (state.ymin + margin_y)
    } else if state.trace_y > state.ymax - margin_y {
        state.trace_y - (state.ymax - margin_y)
    } else {
        0.0
    }
    .clamp(-max_shift, max_shift);
    if shift_y != 0.0 {
        state.ymin += shift_y;
        state.ymax += shift_y;
    }
}

pub(crate) fn enter(state: &mut State) {
    if !state
        .functions
        .iter()
        .any(|function| function.valid && function.visible && !function.text.trim().is_empty())
    {
        return;
    }
    state.trace = true;
    state.trace_follow = false;
    if !(state.xmin < state.trace_x && state.trace_x < state.xmax) {
        state.trace_x = if state.xmin < 0.0 && 0.0 < state.xmax {
            0.0
        } else {
            (state.xmin + state.xmax) / 2.0
        };
    }
    if !(state.ymin < state.trace_y && state.trace_y < state.ymax) {
        state.trace_y = if state.ymin < 0.0 && 0.0 < state.ymax {
            0.0
        } else {
            (state.ymin + state.ymax) / 2.0
        };
    }
}

fn switch_function(state: &mut State, direction: isize) {
    let length = state.functions.len();
    if length == 0 {
        return;
    }
    let mut index = state.trace_function;
    for _ in 0..length {
        index = if direction < 0 {
            (index + length - 1) % length
        } else {
            (index + 1) % length
        };
        let function = &state.functions[index];
        if function.valid && function.visible && !function.text.trim().is_empty() {
            if let Some((min, max)) = function.domain
                && (state.trace_x < min || state.trace_x > max)
            {
                continue;
            }
            state.trace_function = index;
            return;
        }
    }
}

pub(crate) fn handle(ui: &mut Ui, state: &mut State, angle: AngleMode) {
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);
    if ui.take(Key::OK) || ui.take(Key::EXE) {
        if state.trace_follow {
            state.trace_follow = false;
        } else if let Some(index) = nearest_curve(state, angle) {
            state.trace_function = index;
            state.trace_follow = true;
            if let Some(value) = curve_value(state, index, angle) {
                state.trace_y = value;
            }
        }
        return;
    }

    let step_x = (state.xmax - state.xmin) * 2.0 / f64::from(PLOT_W);
    let step_y = (state.ymax - state.ymin) * 2.0 / f64::from(PLOT_H);
    if state.trace_follow {
        if left {
            state.trace_x -= step_x;
        }
        if right {
            state.trace_x += step_x;
        }
        if up {
            switch_function(state, -1);
        }
        if down {
            switch_function(state, 1);
        }
        if let Some(function) = state.functions.get(state.trace_function)
            && let Some((min, max)) = function.domain
        {
            state.trace_x = state.trace_x.clamp(min, max);
        }
        if let Some(value) = curve_value(state, state.trace_function, angle) {
            state.trace_y = value;
        }
    } else {
        if left {
            state.trace_x -= step_x;
        }
        if right {
            state.trace_x += step_x;
        }
        if up {
            state.trace_y += step_y;
        }
        if down {
            state.trace_y -= step_y;
        }
    }
    ensure_visible(state);
}
