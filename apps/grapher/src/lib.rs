// SPDX-License-Identifier: GPL-3.0-only
//! Grapher: expressions, graph and table, built on the shared math library.
//!
//! The Expressions tab starts on "Add an equation", like the original: a template
//! chooser prefills the new function. OK edits a function (arrows move the cursor, OK
//! validates), and EXE opens its options (show/hide, plot domain, follow).
//! The graph can be traced point by point, and the table has its own range.

#![no_std]

extern crate alloc;

mod strings;

use alloc::{boxed::Box, format, string::String, vec::Vec};
use graphite_ui::{Align, Command, Font, Icon, Shape, Ui, color::*, text_size};
use librecalc_abi::{Key, Rect, setting};
use librecalc_math::{AngleMode, Arena, CompiledFn, MathContext, Scalar};

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::ChartSpline, EMERALD_600),
    EXAM
);

const MAX_FUNCS: usize = 4;
const MAX_EXPR: usize = 64;
const PLOT_W: i16 = 300;
const PLOT_H: i16 = 150;
const TABLE_VISIBLE: usize = 8;
const TABLE_MAX_ROWS: usize = 1000;
const COLORS: [u16; MAX_FUNCS] = [SKY_400, EMERALD_600, ROSE_500, VIOLET_500];
const TEMPLATES: [&str; 11] = [
    "x", "x^2", "x^3", "1/x", "sqrt(x)", "sin(x)", "cos(x)", "exp(x)", "ln(x)", "abs(x)", "",
];
const TEMPLATE_WINDOW: usize = 6;
/// Function names, in f(x), g(x), h(x), k(x) order.
const NAMES: [&str; MAX_FUNCS] = ["f", "g", "h", "k"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Expressions,
    Graph,
    Table,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FunctionKind {
    Constant,
    Linear,
    Affine,
    Quadratic,
    Cubic,
    Polynomial,
    Rational,
    Inverse,
    Trig,
    Exponential,
    Logarithm,
    Sqrt,
    Abs,
    Other,
}

impl FunctionKind {
    fn label(self, s: &strings::Strings) -> &'static str {
        match self {
            Self::Constant => s.type_constant,
            Self::Linear => s.type_linear,
            Self::Affine => s.type_affine,
            Self::Quadratic => s.type_quadratic,
            Self::Cubic => s.type_cubic,
            Self::Polynomial => s.type_polynomial,
            Self::Rational => s.type_rational,
            Self::Inverse => s.type_inverse,
            Self::Trig => s.type_trig,
            Self::Exponential => s.type_exponential,
            Self::Logarithm => s.type_logarithm,
            Self::Sqrt => s.type_sqrt,
            Self::Abs => s.type_abs,
            Self::Other => s.type_function,
        }
    }
}

enum Modal {
    None,
    Templates(usize),
    TableSettings(usize, String),
    FunctionOptions {
        function: usize,
        row: usize,
        buffer: String,
    },
}

struct Function {
    text: String,
    compiled: Option<CompiledFn>,
    valid: bool,
    kind: FunctionKind,
    visible: bool,
    /// None means automatic (]−∞; +∞[).
    domain: Option<(f64, f64)>,
}

fn function(text: &str) -> Function {
    Function {
        text: String::from(text),
        compiled: None,
        valid: false,
        kind: FunctionKind::Other,
        visible: true,
        domain: None,
    }
}

struct State {
    tab: Tab,
    /// A function index, or `functions.len()` for the "Add an equation" row.
    selected: usize,
    functions: Vec<Function>,
    dirty: bool,
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    table_start: f64,
    table_end: f64,
    table_step: f64,
    table_offset: usize,
    modal: Modal,
    editing: bool,
    cursor: usize,
    trace: bool,
    trace_follow: bool,
    trace_function: usize,
    trace_x: f64,
    trace_y: f64,
    ctx: MathContext,
    _arena: Box<Arena>,
}

fn main() -> u32 {
    let mut arena = Box::new(Arena::new());
    let arena_ptr: *mut Arena = &mut *arena;
    let ctx = MathContext {
        arena_ptr,
        vars: [Scalar::Rational(0, 1); 26],
        ans: Scalar::Rational(0, 1),
        cas_hook: None,
    };
    let mut state = Box::new(State {
        tab: Tab::Expressions,
        selected: 0,
        functions: Vec::new(),
        dirty: true,
        xmin: -5.0,
        xmax: 5.0,
        ymin: -2.5,
        ymax: 2.5,
        table_start: -5.0,
        table_end: 5.0,
        table_step: 1.0,
        table_offset: 0,
        modal: Modal::None,
        editing: false,
        cursor: 0,
        trace: false,
        trace_follow: false,
        trace_function: 0,
        trace_x: 0.0,
        trace_y: 0.0,
        ctx,
        _arena: arena,
    });
    recompile(&mut *state);
    graphite_ui::run(|ui| render(ui, &mut *state))
}

fn reset_window(state: &mut State) {
    state.xmin = -5.0;
    state.xmax = 5.0;
    state.ymin = -2.5;
    state.ymax = 2.5;
}

fn zoom(state: &mut State, factor: f64) {
    let cx = (state.xmin + state.xmax) / 2.0;
    let cy = (state.ymin + state.ymax) / 2.0;
    let half_width = (state.xmax - state.xmin) / 2.0 * factor;
    let half_height = (state.ymax - state.ymin) / 2.0 * factor;
    if half_width >= 1e-6 && half_width <= 1e12 {
        state.xmin = cx - half_width;
        state.xmax = cx + half_width;
    }
    if half_height >= 1e-6 && half_height <= 1e12 {
        state.ymin = cy - half_height;
        state.ymax = cy + half_height;
    }
}

fn has_expression(state: &State) -> bool {
    state.functions.iter().any(|f| !f.text.trim().is_empty())
}

fn move_left(text: &str, cursor: usize) -> usize {
    let mut index = cursor.min(text.len());
    if index == 0 {
        return 0;
    }
    index -= 1;
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

fn move_right(text: &str, cursor: usize) -> usize {
    let mut index = cursor.min(text.len());
    if index >= text.len() {
        return text.len();
    }
    index += 1;
    while index < text.len() && !text.is_char_boundary(index) {
        index += 1;
    }
    index
}

fn insert_at(state: &mut State, text: &str) {
    if state.selected >= state.functions.len() {
        return;
    }
    let cursor = state.cursor.min(state.functions[state.selected].text.len());
    let f = &mut state.functions[state.selected];
    if !f.text.is_char_boundary(cursor) || f.text.len() + text.len() > MAX_EXPR {
        return;
    }
    f.text.insert_str(cursor, text);
    state.cursor = cursor + text.len();
    state.dirty = true;
}

fn type_at(state: &mut State, c: char) {
    if state.selected >= state.functions.len() {
        return;
    }
    let cursor = state.cursor.min(state.functions[state.selected].text.len());
    let f = &mut state.functions[state.selected];
    if !f.text.is_char_boundary(cursor) || f.text.len() + c.len_utf8() > MAX_EXPR {
        return;
    }
    f.text.insert(cursor, c);
    state.cursor = cursor + c.len_utf8();
    state.dirty = true;
}

fn backspace_at(state: &mut State) {
    if state.selected >= state.functions.len() {
        return;
    }
    let cursor = state.cursor.min(state.functions[state.selected].text.len());
    let f = &mut state.functions[state.selected];
    if cursor == 0 {
        return;
    }
    let start = move_left(&f.text, cursor);
    f.text.remove(start);
    state.cursor = start;
    state.dirty = true;
}

/// Editing the selected function: arrows move the cursor, typing inserts there, and
/// OK/EXE (or Back) leaves editing mode.
fn handle_editing(ui: &mut Ui, state: &mut State) {
    if state.selected >= state.functions.len() {
        state.editing = false;
        return;
    }
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.editing = false;
        return;
    }

    let length = state.functions[state.selected].text.len();
    state.cursor = state.cursor.min(length);
    if ui.take(Key::Left) {
        let next = {
            let text = &state.functions[state.selected].text;
            move_left(text, state.cursor)
        };
        state.cursor = next;
    }
    if ui.take(Key::Right) {
        let next = {
            let text = &state.functions[state.selected].text;
            move_right(text, state.cursor)
        };
        state.cursor = next;
    }
    if ui.take(Key::Backspace) {
        backspace_at(&mut *state);
    }
    let _ = ui.take(Key::Up);
    let _ = ui.take(Key::Down);

    let shift = ui.held(Key::ShiftOn);
    if ui.take(Key::Sin) {
        insert_at(&mut *state, if shift { "asin(" } else { "sin(" });
    }
    if ui.take(Key::Cos) {
        insert_at(&mut *state, if shift { "acos(" } else { "cos(" });
    }
    if ui.take(Key::Tan) {
        insert_at(&mut *state, if shift { "atan(" } else { "tan(" });
    }
    if ui.take(Key::Ln) {
        insert_at(&mut *state, if shift { "exp(" } else { "ln(" });
    }
    if ui.take(Key::Log) {
        insert_at(&mut *state, if shift { "10^" } else { "log(" });
    }
    if ui.take(Key::Sqrt) {
        insert_at(&mut *state, if shift { "^0.5" } else { "sqrt(" });
    }
    if ui.take(Key::Square) {
        insert_at(&mut *state, "^2");
    }
    if ui.take(Key::Pi) {
        insert_at(&mut *state, "π");
    }
    if ui.take(Key::Exp) {
        insert_at(&mut *state, if shift { "i" } else { "e" });
    }
    if ui.take(Key::XNT) {
        insert_at(&mut *state, "x");
    }
    if ui.take(Key::Ans) {
        insert_at(&mut *state, "Ans");
    }
    while let Some(c) = ui.typed() {
        type_at(&mut *state, c);
    }
}

fn add_function(state: &mut State, index: usize) {
    if state.functions.len() >= MAX_FUNCS {
        return;
    }
    let text = TEMPLATES.get(index).copied().unwrap_or("");
    state.functions.push(function(text));
    state.selected = state.functions.len() - 1;
    state.editing = true;
    state.cursor = state.functions[state.selected].text.len();
    state.dirty = true;
}

fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    let (sign, rest) = match text.as_bytes().first().copied() {
        Some(b'-') => (-1.0, &text[1..]),
        Some(b'+') => (1.0, &text[1..]),
        _ => (1.0, text),
    };
    let mut value = 0.0;
    let mut scale = 1.0;
    let mut fraction = false;
    let mut digits = 0;
    for byte in rest.bytes() {
        if byte.is_ascii_digit() {
            value = value * 10.0 + f64::from(byte - b'0');
            if fraction {
                scale *= 10.0;
            }
            digits += 1;
        } else if byte == b'.' && !fraction {
            fraction = true;
        } else {
            return None;
        }
    }
    if digits == 0 {
        None
    } else {
        Some(sign * value / scale)
    }
}

fn apply_number(values: &mut [f64; 3], field: usize, text: &str) {
    let Some(value) = parse_number(text) else {
        return;
    };
    match field {
        0 => values[0] = value,
        1 => values[1] = value,
        _ => {
            if value > 0.0 {
                values[2] = value;
            }
        }
    }
}

fn normalize_values(values: &mut [f64; 3]) {
    if !values[0].is_finite() {
        values[0] = -5.0;
    }
    if !values[1].is_finite() {
        values[1] = 5.0;
    }
    if !values[2].is_finite() || values[2] <= 0.0 {
        values[2] = 1.0;
    }
    if values[1] < values[0] {
        values.swap(0, 1);
    }
    if values[1] <= values[0] {
        values[1] = values[0] + 1.0;
    }
}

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
        Some((min, _)) if row == 2 => fmt_num(min),
        Some((_, max)) if row == 3 => fmt_num(max),
        _ => String::new(),
    }
}

fn normalize_domain(domain: &mut Option<(f64, f64)>) {
    let Some((mut min, mut max)) = *domain else {
        return;
    };
    if !min.is_finite() || !max.is_finite() {
        *domain = None;
        return;
    }
    if min > max {
        core::mem::swap(&mut min, &mut max);
    }
    if min == max {
        max = min + 1.0;
    }
    *domain = Some((min, max));
}

fn table_rows(state: &State) -> usize {
    let span = state.table_end - state.table_start;
    if !(span > 0.0) || !(state.table_step > 0.0) {
        return 1;
    }
    let count = (span / state.table_step) as i64 + 1;
    count.clamp(1, TABLE_MAX_ROWS as i64) as usize
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    abs(a - b) <= tolerance
}

fn has_high_power(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'^' {
            index += 1;
            if index < bytes.len() && bytes[index] == b'(' {
                index += 1;
            }
            if index < bytes.len() && (bytes[index] == b'+' || bytes[index] == b'-') {
                index += 1;
            }
            let mut value = 0u32;
            let mut digits = false;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                value = value.saturating_mul(10).saturating_add(u32::from(bytes[index] - b'0'));
                index += 1;
                digits = true;
            }
            if digits && value >= 4 {
                return true;
            }
        } else {
            index += 1;
        }
    }
    false
}

/// Recognises the kind of a function from its formula and a few samples.
fn classify(ctx: &MathContext, func: &CompiledFn, text: &str) -> FunctionKind {
    let run = |x: f64| librecalc_math::run_f64(ctx, func, x, 0.0, 0.0, AngleMode::Rad);

    if text.contains("sin(")
        || text.contains("cos(")
        || text.contains("tan(")
        || text.contains("sinh(")
        || text.contains("cosh(")
        || text.contains("tanh(")
    {
        return FunctionKind::Trig;
    }
    if text.contains("exp(") || text.contains("e^") || text.contains("^x") {
        return FunctionKind::Exponential;
    }
    if text.contains("ln(") || text.contains("log(") || text.contains("logb(") {
        return FunctionKind::Logarithm;
    }
    if text.contains("sqrt(")
        || text.contains('√')
        || text.contains("^0.5")
        || text.contains("^(1/2)")
    {
        return FunctionKind::Sqrt;
    }
    if text.contains("abs(") || text.contains('|') {
        return FunctionKind::Abs;
    }

    // x·f(x) constant and non-zero: an inverse function.
    let products = [run(1.0) * 1.0, run(2.0) * 2.0, run(3.0) * 3.0];
    if products.iter().all(|value| value.is_finite()) {
        let scale = products
            .iter()
            .fold(0.0, |max, &value| if abs(value) > max { abs(value) } else { max });
        let tolerance = 1e-6 * (1.0 + scale);
        if products
            .iter()
            .all(|&value| close(value, products[0], tolerance))
            && !close(products[0], 0.0, tolerance)
        {
            return FunctionKind::Inverse;
        }
    }

    // Finite differences on six consecutive points.
    let points = [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0];
    let mut values = [0.0; 6];
    for (index, &x) in points.iter().enumerate() {
        let value = run(x);
        if !value.is_finite() {
            return if text.contains('/') {
                FunctionKind::Rational
            } else {
                FunctionKind::Other
            };
        }
        values[index] = value;
    }
    let scale = values
        .iter()
        .fold(0.0, |max, &value| if abs(value) > max { abs(value) } else { max });
    let tolerance = 1e-6 * (1.0 + scale);

    if values.iter().all(|&value| close(value, values[0], tolerance)) {
        return FunctionKind::Constant;
    }
    let d1 = [
        values[1] - values[0],
        values[2] - values[1],
        values[3] - values[2],
        values[4] - values[3],
        values[5] - values[4],
    ];
    if d1.iter().all(|&value| close(value, d1[0], tolerance)) {
        return if close(values[2], 0.0, tolerance) {
            FunctionKind::Linear
        } else {
            FunctionKind::Affine
        };
    }
    let d2 = [d1[1] - d1[0], d1[2] - d1[1], d1[3] - d1[2], d1[4] - d1[3]];
    if d2.iter().all(|&value| close(value, d2[0], tolerance)) {
        return FunctionKind::Quadratic;
    }
    let d3 = [d2[1] - d2[0], d2[2] - d2[1], d2[3] - d2[2]];
    if d3.iter().all(|&value| close(value, d3[0], tolerance)) {
        return FunctionKind::Cubic;
    }
    let d4 = [d3[1] - d3[0], d3[2] - d3[1]];
    if close(d4[0], d4[1], tolerance) && !close(d4[0], 0.0, tolerance) {
        return FunctionKind::Polynomial;
    }
    if has_high_power(text) {
        return FunctionKind::Polynomial;
    }
    if text.contains('/') {
        FunctionKind::Rational
    } else {
        FunctionKind::Other
    }
}

fn curve_value(state: &State, index: usize, angle: AngleMode) -> Option<f64> {
    let f = state.functions.get(index)?;
    if !f.visible {
        return None;
    }
    if let Some((min, max)) = f.domain {
        if state.trace_x < min || state.trace_x > max {
            return None;
        }
    }
    let compiled = f.compiled.as_ref()?;
    let value = librecalc_math::run_f64(&state.ctx, compiled, state.trace_x, 0.0, 0.0, angle);
    value.is_finite().then_some(value)
}

fn nearest_curve(state: &State, angle: AngleMode) -> Option<usize> {
    let mut best: Option<(usize, f64)> = None;
    for (index, f) in state.functions.iter().enumerate() {
        if !f.valid || f.text.trim().is_empty() {
            continue;
        }
        if let Some(value) = curve_value(state, index, angle) {
            let distance = abs(value - state.trace_y);
            if best.map_or(true, |(_, best_distance)| distance < best_distance) {
                best = Some((index, distance));
            }
        }
    }
    best.map(|(index, _)| index)
}

/// Pans the window so the cursor stays in the central area; this is what lets the user
/// keep moving past the edge of the visible range.
fn ensure_visible(state: &mut State) {
    let margin_x = (state.xmax - state.xmin) * 0.15;
    let margin_y = (state.ymax - state.ymin) * 0.15;

    let mut shift_x = 0.0;
    if state.trace_x < state.xmin + margin_x {
        shift_x = state.trace_x - (state.xmin + margin_x);
    } else if state.trace_x > state.xmax - margin_x {
        shift_x = state.trace_x - (state.xmax - margin_x);
    }
    if shift_x != 0.0 {
        state.xmin += shift_x;
        state.xmax += shift_x;
    }

    let max_shift = (state.ymax - state.ymin) * 0.5;
    let mut shift_y = 0.0;
    if state.trace_y < state.ymin + margin_y {
        shift_y = state.trace_y - (state.ymin + margin_y);
    } else if state.trace_y > state.ymax - margin_y {
        shift_y = state.trace_y - (state.ymax - margin_y);
    }
    if shift_y > max_shift {
        shift_y = max_shift;
    } else if shift_y < -max_shift {
        shift_y = -max_shift;
    }
    if shift_y != 0.0 {
        state.ymin += shift_y;
        state.ymax += shift_y;
    }
}

fn enter_trace(state: &mut State) {
    if !state
        .functions
        .iter()
        .any(|f| f.valid && f.visible && !f.text.trim().is_empty())
    {
        return;
    }
    state.trace = true;
    state.trace_follow = false;

    if !(state.trace_x > state.xmin && state.trace_x < state.xmax) {
        state.trace_x = 0.0;
        if !(state.trace_x > state.xmin && state.trace_x < state.xmax) {
            state.trace_x = (state.xmin + state.xmax) / 2.0;
        }
    }
    if !(state.trace_y > state.ymin && state.trace_y < state.ymax) {
        state.trace_y = 0.0;
        if !(state.trace_y > state.ymin && state.trace_y < state.ymax) {
            state.trace_y = (state.ymin + state.ymax) / 2.0;
        }
    }
}

fn switch_trace(state: &mut State, direction: isize) {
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
        let f = &state.functions[index];
        if f.valid && f.visible && !f.text.trim().is_empty() {
            if let Some((min, max)) = f.domain {
                if state.trace_x < min || state.trace_x > max {
                    continue;
                }
            }
            state.trace_function = index;
            return;
        }
    }
}

fn handle_trace(ui: &mut Ui, state: &mut State) {
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);
    let angle = angle_mode();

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
            switch_trace(&mut *state, -1);
        }
        if down {
            switch_trace(&mut *state, 1);
        }
        if let Some(f) = state.functions.get(state.trace_function) {
            if let Some((min, max)) = f.domain {
                if state.trace_x < min {
                    state.trace_x = min;
                } else if state.trace_x > max {
                    state.trace_x = max;
                }
            }
        }
        if let Some(value) = curve_value(state, state.trace_function, angle) {
            state.trace_y = value;
        }
        ensure_visible(state);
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
        ensure_visible(state);
    }
}

fn handle_keys(ui: &mut Ui, state: &mut State) {
    // Modals handle their own keys inside their overlay layer (see draw_modal).
    if !matches!(state.modal, Modal::None) {
        return;
    }
    if state.editing {
        handle_editing(ui, state);
        return;
    }
    if ui.take(Key::Back) {
        if state.trace {
            state.trace = false;
        } else {
            ui.exit(0);
        }
        return;
    }
    if state.tab == Tab::Graph && state.trace {
        handle_trace(ui, state);
        return;
    }

    let shift = ui.held(Key::ShiftOn);
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);

    if state.tab == Tab::Graph && shift {
        let dx = (state.xmax - state.xmin) * 0.08;
        let dy = (state.ymax - state.ymin) * 0.08;
        if left {
            state.xmin -= dx;
            state.xmax -= dx;
        }
        if right {
            state.xmin += dx;
            state.xmax += dx;
        }
        if up {
            state.ymin += dy;
            state.ymax += dy;
        }
        if down {
            state.ymin -= dy;
            state.ymax -= dy;
        }
    } else {
        if left {
            state.tab = match state.tab {
                Tab::Expressions => Tab::Table,
                Tab::Graph => Tab::Expressions,
                Tab::Table => Tab::Graph,
            };
        }
        if right {
            state.tab = match state.tab {
                Tab::Expressions => Tab::Graph,
                Tab::Graph => Tab::Table,
                Tab::Table => Tab::Expressions,
            };
        }
        match state.tab {
            Tab::Expressions => {
                let max = if state.functions.len() < MAX_FUNCS {
                    state.functions.len()
                } else {
                    state.functions.len().saturating_sub(1)
                };
                if state.selected > max {
                    state.selected = max;
                }
                if up {
                    state.selected = state.selected.saturating_sub(1);
                }
                if down && state.selected < max {
                    state.selected += 1;
                }
            }
            Tab::Table => {
                let max = table_rows(state).saturating_sub(TABLE_VISIBLE);
                state.table_offset = state.table_offset.min(max);
                if up {
                    state.table_offset = state.table_offset.saturating_sub(1);
                }
                if down {
                    state.table_offset = (state.table_offset + 1).min(max);
                }
            }
            Tab::Graph => {}
        }
    }

    if state.tab == Tab::Graph {
        if !shift && down {
            enter_trace(&mut *state);
            return;
        }
        if ui.take(Key::Plus) {
            zoom(&mut *state, 0.75);
        }
        if ui.take(Key::Minus) {
            zoom(&mut *state, 1.0 / 0.75);
        }
        if ui.take(Key::OK) || ui.take(Key::EXE) {
            reset_window(&mut *state);
        }
        return;
    }

    if state.tab == Tab::Table {
        if ui.take(Key::OK) || ui.take(Key::EXE) {
            let buffer = fmt_num(state.table_start);
            state.modal = Modal::TableSettings(0, buffer);
        }
        return;
    }

    // Expressions, not editing: OK edits the selected function.
    let count = state.functions.len();
    if ui.take(Key::Toolbox) && count < MAX_FUNCS {
        state.modal = Modal::Templates(0);
        return;
    }
    if state.selected >= count {
        // "Add an equation" row: OK/EXE opens the template chooser.
        if (ui.take(Key::OK) || ui.take(Key::EXE)) && count < MAX_FUNCS {
            state.modal = Modal::Templates(0);
        }
        return;
    }

    if ui.take(Key::OK) {
        state.editing = true;
        state.cursor = state.functions[state.selected].text.len();
        return;
    }
    if ui.take(Key::EXE) {
        state.modal = Modal::FunctionOptions {
            function: state.selected,
            row: 0,
            buffer: String::new(),
        };
        return;
    }
    if ui.take(Key::Backspace) && state.functions[state.selected].text.is_empty() {
        state.functions.remove(state.selected);
        state.selected = state.selected.min(state.functions.len());
    }
}

fn recompile(state: &mut State) {
    let State {
        functions,
        dirty,
        ctx,
        ..
    } = state;
    *dirty = false;
    librecalc_math::reset_arena(&mut *ctx);
    for f in functions.iter_mut() {
        f.compiled = None;
        f.valid = false;
        f.kind = FunctionKind::Other;
        let text = String::from(f.text.trim());
        if text.is_empty() {
            continue;
        }
        if let Ok(id) = librecalc_math::parse(&mut *ctx, &text) {
            let mut compiled = CompiledFn::default();
            if librecalc_math::compile(&*ctx, id, &mut compiled).is_ok() {
                let kind = classify(&*ctx, &compiled, &text);
                f.compiled = Some(compiled);
                f.valid = true;
                f.kind = kind;
            }
        }
    }
}

fn render(ui: &mut Ui, state: &mut State) {
    handle_keys(ui, &mut *state);
    if state.dirty {
        recompile(&mut *state);
    }
    let s = strings::get();
    let angle = angle_mode();

    ui.status_bar(s.app_name);
    draw_tabs(ui, &*state, s);

    match state.tab {
        Tab::Expressions => draw_expressions(ui, &*state, s),
        Tab::Graph => {
            if has_expression(state) {
                draw_graph(ui, &*state, angle);
            } else {
                draw_empty(ui, s);
            }
        }
        Tab::Table => draw_table(ui, &*state, s, angle),
    }

    match state.tab {
        Tab::Expressions => {
            if state.editing {
                ui.hints(&[("OK", s.validate)]);
            } else if state.selected < state.functions.len() {
                ui.hints(&[("OK", s.edit), ("EXE", s.options), ("Back", s.quit)]);
            } else {
                ui.hints(&[("OK", s.add), ("Back", s.quit)]);
            }
        }
        Tab::Graph => {
            if state.trace {
                let action = if state.trace_follow { s.free } else { s.follow };
                ui.hints(&[("Arrows", s.pan), ("OK", action), ("Back", s.quit)]);
            } else {
                ui.hints(&[("+/-", s.zoom), ("Down", s.trace), ("Back", s.quit)]);
            }
        }
        Tab::Table => ui.hints(&[("OK", s.table_settings), ("Back", s.quit)]),
    }

    draw_modal(ui, state, s);
}

fn draw_tabs(ui: &mut Ui, state: &State, s: &strings::Strings) {
    let theme = ui.theme;
    let tabs = [
        (Tab::Expressions, s.expressions),
        (Tab::Graph, s.graph),
        (Tab::Table, s.table),
    ];
    ui.row()
        .padding(10, 4)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            for (tab, label) in tabs {
                let active = state.tab == tab;
                let background = if active { theme.accent } else { theme.surface };
                let foreground = if active { theme.background } else { theme.secondary };
                ui.row()
                    .background(background)
                    .radius(8)
                    .padding(10, 4)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text(label).font(Font::SmallStrong).color(foreground);
                    });
            }
        });
}

fn draw_empty(ui: &mut Ui, s: &strings::Strings) {
    let theme = ui.theme;
    ui.column()
        .grow(1)
        .padding(16, 16)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            ui.spacer();
            ui.text(s.no_function)
                .font(Font::BodyStrong)
                .color(theme.secondary);
            ui.text(s.add_equation)
                .font(Font::Small)
                .color(theme.secondary);
            ui.spacer();
        });
}

fn draw_expressions(ui: &mut Ui, state: &State, s: &strings::Strings) {
    let theme = ui.theme;
    ui.column()
        .grow(1)
        .padding(10, 6)
        .gap(4)
        .show(|ui| {
            for (index, f) in state.functions.iter().enumerate() {
                let selected = index == state.selected;
                let background = if selected { theme.track } else { theme.surface };
                let color = if f.valid || f.text.trim().is_empty() {
                    COLORS[index]
                } else {
                    AMBER_600
                };
                let mut text = f.text.clone();
                if selected && state.editing {
                    let cursor = state.cursor.min(text.len());
                    if text.is_char_boundary(cursor) {
                        text.insert(cursor, '|');
                    }
                }
                let visible = f.visible;
                ui.row()
                    .background(background)
                    .radius(8)
                    .padding(8, 6)
                    .gap(6)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.column()
                            .width(10)
                            .height(10)
                            .radius(5)
                            .background(color)
                            .show(|_| {});
                        ui.text(&format!("{}(x) =", NAMES[index]))
                            .font(Font::SmallStrong)
                            .color(if visible { color } else { theme.secondary });
                        ui.text(&text)
                            .font(Font::BodyStrong)
                            .color(if visible { theme.text } else { theme.secondary });
                        ui.spacer();
                        ui.row()
                            .background(if selected { theme.surface } else { theme.track })
                            .radius(4)
                            .padding(4, 1)
                            .show(|ui| {
                                ui.text("...")
                                    .font(Font::SmallStrong)
                                    .color(theme.secondary);
                            });
                    });
                if selected && f.valid {
                    ui.row().padding(24, 0).show(|ui| {
                        ui.text(f.kind.label(s))
                            .font(Font::Small)
                            .color(theme.secondary);
                    });
                }
            }

            // "Add an equation" row, always last (hidden once the list is full).
            if state.functions.len() < MAX_FUNCS {
                let selected = state.selected >= state.functions.len();
                let background = if selected { theme.track } else { theme.surface };
                let foreground = if selected { theme.accent } else { theme.text };
                ui.row()
                    .background(background)
                    .radius(8)
                    .padding(8, 6)
                    .gap(8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.text("+")
                            .font(Font::TitleStrong)
                            .color(if selected { theme.accent } else { theme.secondary });
                        ui.text(s.add_equation)
                            .font(Font::BodyStrong)
                            .color(foreground);
                    });
            }

            ui.text(s.empty).font(Font::Small).color(theme.secondary);
        });
}

fn fill(rect: Rect, color: u16, alpha: u8) -> Command {
    Command {
        rect,
        clip: Rect::default(),
        color,
        shape: Shape::Fill { radius: 0, alpha },
    }
}

fn text_command(x: i16, y: i16, text: &str, font: Font, color: u16) -> Command {
    let size = text_size(text, font);
    Command {
        rect: Rect {
            x,
            y,
            width: size.width,
            height: size.height,
        },
        clip: Rect::default(),
        color,
        shape: Shape::Text(String::from(text), font),
    }
}

fn abs(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

/// The angle unit picked in the system settings, as in the Calculation app.
fn angle_mode() -> AngleMode {
    match librecalc_abi::setting(setting::ANGLE_UNIT).unwrap_or(0) {
        1 => AngleMode::Deg,
        2 => AngleMode::Grad,
        _ => AngleMode::Rad,
    }
}

fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let mut base = 1.0;
    while base * 10.0 <= raw {
        base *= 10.0;
    }
    while base > raw {
        base /= 10.0;
    }
    for multiple in [1.0, 2.0, 5.0, 10.0] {
        if base * multiple >= raw {
            return base * multiple;
        }
    }
    base * 10.0
}

fn x_to_px(x: f64, state: &State) -> i16 {
    (((x - state.xmin) / (state.xmax - state.xmin)) * f64::from(PLOT_W)) as i16
}

fn y_to_px(y: f64, state: &State) -> i16 {
    (((state.ymax - y) / (state.ymax - state.ymin)) * f64::from(PLOT_H)) as i16
}

fn fmt_num(value: f64) -> String {
    if !value.is_finite() {
        return String::from("-");
    }
    let mut text = format!("{value:.3}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" {
        text = String::from("0");
    }
    text
}

fn draw_graph(ui: &mut Ui, state: &State, angle: AngleMode) {
    let theme = ui.theme;
    let mut shapes: Vec<Command> = Vec::new();
    let plot = Rect {
        x: 0,
        y: 0,
        width: PLOT_W,
        height: PLOT_H,
    };
    shapes.push(fill(plot, theme.surface, 255));

    let x0_visible = state.xmin <= 0.0 && 0.0 <= state.xmax;
    let y0_visible = state.ymin <= 0.0 && 0.0 <= state.ymax;
    let xstep = nice_step((state.xmax - state.xmin) / 8.0);
    let ystep = nice_step((state.ymax - state.ymin) / 5.0);

    // Vertical grid lines and their x labels.
    let first = (state.xmin / xstep) as i64;
    let mut tick = first as f64 * xstep;
    if tick < state.xmin {
        tick += xstep;
    }
    let mut count = 0;
    while tick <= state.xmax && count < 64 {
        let px = x_to_px(tick, state);
        shapes.push(fill(
            Rect {
                x: px,
                y: 0,
                width: 1,
                height: PLOT_H,
            },
            theme.track,
            255,
        ));
        if abs(tick) > xstep * 1e-6 {
            let label = fmt_num(tick);
            let size = text_size(&label, Font::Small);
            let max_x = (PLOT_W - size.width).max(0);
            let lx = (px - size.width / 2).clamp(0, max_x);
            let ly = if y0_visible {
                (y_to_px(0.0, state) + 2).clamp(0, (PLOT_H - size.height).max(0))
            } else {
                (PLOT_H - size.height - 1).max(0)
            };
            shapes.push(text_command(lx, ly, &label, Font::Small, theme.secondary));
        }
        tick += xstep;
        count += 1;
    }

    // Horizontal grid lines and their y labels.
    let first = (state.ymin / ystep) as i64;
    let mut tick = first as f64 * ystep;
    if tick < state.ymin {
        tick += ystep;
    }
    let mut count = 0;
    while tick <= state.ymax && count < 64 {
        let py = y_to_px(tick, state);
        shapes.push(fill(
            Rect {
                x: 0,
                y: py,
                width: PLOT_W,
                height: 1,
            },
            theme.track,
            255,
        ));
        if abs(tick) > ystep * 1e-6 {
            let label = fmt_num(tick);
            let size = text_size(&label, Font::Small);
            let max_x = (PLOT_W - size.width).max(0);
            let lx = if x0_visible {
                (x_to_px(0.0, state) + 2).clamp(0, max_x)
            } else {
                2
            };
            let max_y = (PLOT_H - size.height).max(0);
            let ly = (py - size.height / 2).clamp(0, max_y);
            shapes.push(text_command(lx, ly, &label, Font::Small, theme.secondary));
        }
        tick += ystep;
        count += 1;
    }

    // Axes on top of the grid.
    if y0_visible {
        let py = y_to_px(0.0, state);
        shapes.push(fill(
            Rect {
                x: 0,
                y: py,
                width: PLOT_W,
                height: 1,
            },
            theme.secondary,
            255,
        ));
    }
    if x0_visible {
        let px = x_to_px(0.0, state);
        shapes.push(fill(
            Rect {
                x: px,
                y: 0,
                width: 1,
                height: PLOT_H,
            },
            theme.secondary,
            255,
        ));
    }

    // Curves: connect consecutive columns with vertical bars (two pixels per sample).
    for (index, f) in state.functions.iter().enumerate() {
        let Some(compiled) = f.compiled.as_ref() else {
            continue;
        };
        if f.text.trim().is_empty() {
            continue;
        }
        if !f.visible {
            continue;
        }
        let domain = f.domain;
        let color = COLORS[index];
        let mut previous: Option<i16> = None;
        for px in (0..PLOT_W).step_by(2) {
            let x = state.xmin
                + (f64::from(px) + 1.0) * (state.xmax - state.xmin) / f64::from(PLOT_W);
            if let Some((min, max)) = domain {
                if x < min || x > max {
                    previous = None;
                    continue;
                }
            }
            let y = librecalc_math::run_f64(&state.ctx, compiled, x, 0.0, 0.0, angle);
            let py = if y.is_finite() {
                let value = y_to_px(y, state);
                if value > -PLOT_H && value < PLOT_H * 2 {
                    Some(value)
                } else {
                    None
                }
            } else {
                None
            };
            match (previous, py) {
                (Some(from), Some(to)) if (from - to).abs() <= PLOT_H => {
                    let (top, length) = if from <= to {
                        (from, to - from + 1)
                    } else {
                        (to, from - to + 1)
                    };
                    shapes.push(fill(
                        Rect {
                            x: px,
                            y: top,
                            width: 2,
                            height: length,
                        },
                        color,
                        255,
                    ));
                }
                (_, Some(to)) => shapes.push(fill(
                    Rect {
                        x: px,
                        y: to,
                        width: 2,
                        height: 2,
                    },
                    color,
                    255,
                )),
                _ => {}
            }
            previous = py;
        }
    }

    if state.trace {
        let px = x_to_px(state.trace_x, state).clamp(0, PLOT_W - 1);
        let follow_value = if state.trace_follow {
            curve_value(state, state.trace_function, angle)
        } else {
            None
        };
        let y = if state.trace_follow {
            follow_value.unwrap_or(state.trace_y)
        } else {
            state.trace_y
        };
        let py = y_to_px(y, state);
        shapes.push(fill(
            Rect {
                x: px,
                y: 0,
                width: 1,
                height: PLOT_H,
            },
            theme.track,
            255,
        ));
        let guide_y = py.clamp(-2, PLOT_H + 2);
        shapes.push(fill(
            Rect {
                x: 0,
                y: guide_y,
                width: PLOT_W,
                height: 1,
            },
            theme.track,
            255,
        ));
        if py > -4 && py < PLOT_H + 4 {
            shapes.push(fill(
                Rect {
                    x: px - 3,
                    y: py,
                    width: 7,
                    height: 1,
                },
                theme.text,
                255,
            ));
            shapes.push(fill(
                Rect {
                    x: px,
                    y: py - 3,
                    width: 1,
                    height: 7,
                },
                theme.text,
                255,
            ));
        }
    }

    let info = if state.trace {
        if state.trace_follow {
            let index = state.trace_function.min(MAX_FUNCS - 1);
            match curve_value(state, state.trace_function, angle) {
                Some(value) => format!(
                    "{}({}) = {}",
                    NAMES[index],
                    fmt_num(state.trace_x),
                    fmt_num(value)
                ),
                None => format!("{}({}) = -", NAMES[index], fmt_num(state.trace_x)),
            }
        } else {
            format!(
                "x = {}    y = {}",
                fmt_num(state.trace_x),
                fmt_num(state.trace_y)
            )
        }
    } else {
        format!(
            "x: {} .. {}    y: {} .. {}",
            fmt_num(state.xmin),
            fmt_num(state.xmax),
            fmt_num(state.ymin),
            fmt_num(state.ymax)
        )
    };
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

fn draw_table(ui: &mut Ui, state: &State, s: &strings::Strings, angle: AngleMode) {
    let theme = ui.theme;
    let empty = !has_expression(state);
    let rows = table_rows(state);
    let step = state.table_step;
    let max_offset = rows.saturating_sub(TABLE_VISIBLE);
    let offset = state.table_offset.min(max_offset);

    ui.column()
        .grow(1)
        .padding(6, 4)
        .gap(2)
        .show(|ui| {
            // The table's own interval, on top of the table.
            ui.row()
                .background(theme.surface)
                .radius(8)
                .padding(8, 4)
                .gap(6)
                .align(Align::Center)
                .show(|ui| {
                    ui.text(&format!("{}: {}", s.x_start, fmt_num(state.table_start)))
                        .font(Font::Small)
                        .color(theme.secondary);
                    ui.text(&format!("{}: {}", s.x_end, fmt_num(state.table_end)))
                        .font(Font::Small)
                        .color(theme.secondary);
                    ui.text(&format!("{}: {}", s.step, fmt_num(state.table_step)))
                        .font(Font::Small)
                        .color(theme.secondary);
                });

            if empty {
                ui.text(s.no_function)
                    .font(Font::Small)
                    .color(theme.secondary);
                return;
            }

            ui.row().gap(4).show(|ui| {
                ui.text("x").font(Font::SmallStrong).grow(1);
                for (index, f) in state.functions.iter().enumerate() {
                    if f.text.trim().is_empty() {
                        continue;
                    }
                    ui.text(&format!("{}(x)", NAMES[index]))
                        .font(Font::SmallStrong)
                        .color(COLORS[index])
                        .grow(1);
                }
            });
            for row in 0..TABLE_VISIBLE.min(rows) {
                let x = state.table_start + (offset + row) as f64 * step;
                ui.row().gap(4).show(|ui| {
                    ui.text(&fmt_num(x)).font(Font::Small).grow(1);
                    for f in state.functions.iter() {
                        if f.text.trim().is_empty() {
                            continue;
                        }
                        let value = f
                            .compiled
                            .as_ref()
                            .map(|compiled| {
                                librecalc_math::run_f64(
                                    &state.ctx,
                                    compiled,
                                    x,
                                    0.0,
                                    0.0,
                                    angle,
                                )
                            })
                            .filter(|value| value.is_finite());
                        let text = value.map_or_else(|| String::from("-"), fmt_num);
                        ui.text(&text).font(Font::Small).grow(1);
                    }
                });
            }
        });
}

fn draw_modal(ui: &mut Ui, state: &mut State, s: &strings::Strings) {
    let theme = ui.theme;
    let modal = core::mem::replace(&mut state.modal, Modal::None);
    match modal {
        Modal::None => {}
        Modal::Templates(mut selected) => {
            let mut chosen = false;
            let mut close = false;
            ui.overlay(Align::Center)
                .width(270)
                .background(theme.surface)
                .radius(14)
                .padding(12, 10)
                .gap(4)
                .show(|ui| {
                    if ui.take(Key::Back) {
                        close = true;
                    }
                    if ui.take(Key::Up) {
                        selected = selected.saturating_sub(1);
                    }
                    if ui.take(Key::Down) && selected + 1 < TEMPLATES.len() {
                        selected += 1;
                    }
                    if ui.take(Key::OK) || ui.take(Key::EXE) {
                        chosen = true;
                    }

                    ui.text(s.templates).font(Font::TitleStrong);
                    let count = TEMPLATES.len();
                    let first = selected
                        .saturating_sub(TEMPLATE_WINDOW / 2)
                        .min(count.saturating_sub(TEMPLATE_WINDOW));
                    for index in first..(first + TEMPLATE_WINDOW).min(count) {
                        let active = index == selected;
                        let label = if TEMPLATES[index].is_empty() {
                            String::from(s.blank)
                        } else {
                            format!("f(x) = {}", TEMPLATES[index])
                        };
                        ui.row()
                            .background(if active { theme.accent } else { theme.track })
                            .radius(8)
                            .padding(8, 4)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(&label)
                                    .font(Font::BodyStrong)
                                    .color(if active { theme.background } else { theme.text });
                            });
                    }
                });
            if chosen {
                add_function(&mut *state, selected);
            } else if !close {
                state.modal = Modal::Templates(selected);
            }
        }
        Modal::TableSettings(mut field, mut buffer) => {
            let mut values = [state.table_start, state.table_end, state.table_step];
            let mut close = false;
            let labels = [s.x_start, s.x_end, s.step];
            ui.overlay(Align::Center)
                .width(260)
                .background(theme.surface)
                .radius(14)
                .padding(12, 10)
                .gap(4)
                .show(|ui| {
                    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
                        close = true;
                    }
                    let previous = ui.take(Key::Up) || ui.take(Key::Left);
                    let next = ui.take(Key::Down) || ui.take(Key::Right);
                    if ui.take(Key::Backspace) {
                        buffer.pop();
                    }
                    while let Some(c) = ui.typed() {
                        if c.is_ascii_digit() || matches!(c, '.' | '-' | '+') {
                            if buffer.len() < 16 {
                                buffer.push(c);
                            }
                        }
                    }
                    if previous {
                        apply_number(&mut values, field, &buffer);
                        field = field.saturating_sub(1);
                        buffer = fmt_num(values[field]);
                    } else if next {
                        apply_number(&mut values, field, &buffer);
                        field = (field + 1).min(2);
                        buffer = fmt_num(values[field]);
                    }

                    ui.text(s.table_settings).font(Font::TitleStrong);
                    for index in 0..3 {
                        let active = index == field;
                        let value = if active {
                            format!("{}|", buffer)
                        } else {
                            fmt_num(values[index])
                        };
                        ui.row()
                            .background(if active { theme.track } else { theme.surface })
                            .radius(8)
                            .padding(8, 4)
                            .gap(8)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(labels[index])
                                    .font(Font::SmallStrong)
                                    .color(theme.secondary)
                                    .grow(1);
                                ui.text(&value)
                                    .font(Font::BodyStrong)
                                    .color(if active { theme.accent } else { theme.text });
                            });
                    }
                });
            if close {
                apply_number(&mut values, field, &buffer);
                normalize_values(&mut values);
                state.table_start = values[0];
                state.table_end = values[1];
                state.table_step = values[2];
                state.table_offset = 0;
            } else {
                // Keep the fields edited before switching, for the next frame.
                state.table_start = values[0];
                state.table_end = values[1];
                state.table_step = values[2];
                state.modal = Modal::TableSettings(field, buffer);
            }
        }
        Modal::FunctionOptions {
            function,
            mut row,
            mut buffer,
        } => {
            let Some(f) = state.functions.get(function) else {
                return;
            };
            let mut visible = f.visible;
            let mut domain = f.domain;
            let window = (state.xmin, state.xmax);
            if row > 4 {
                row = 4;
            }
            let mut close = false;
            let mut follow = false;
            ui.overlay(Align::Center)
                .width(270)
                .background(theme.surface)
                .radius(14)
                .padding(12, 10)
                .gap(4)
                .show(|ui| {
                    if ui.take(Key::Back) {
                        close = true;
                    }
                    let confirm = ui.take(Key::OK) || ui.take(Key::EXE);
                    let previous = ui.take(Key::Up) || ui.take(Key::Left);
                    let next = ui.take(Key::Down) || ui.take(Key::Right);
                    if ui.take(Key::Backspace) {
                        buffer.pop();
                    }
                    while let Some(c) = ui.typed() {
                        if domain.is_some()
                            && (row == 2 || row == 3)
                            && (c.is_ascii_digit() || matches!(c, '.' | '-' | '+'))
                            && buffer.len() < 16
                        {
                            buffer.push(c);
                        }
                    }
                    if previous || next {
                        apply_bound(&mut domain, row, &buffer);
                        row = if previous {
                            row.saturating_sub(1)
                        } else {
                            (row + 1).min(4)
                        };
                        buffer = if domain.is_some() && (row == 2 || row == 3) {
                            bound_string(domain, row)
                        } else {
                            String::new()
                        };
                    }
                    if confirm {
                        match row {
                            0 => visible = !visible,
                            1 => {
                                if domain.is_some() {
                                    domain = None;
                                    buffer.clear();
                                } else {
                                    domain = Some(window);
                                    buffer = if row == 2 || row == 3 {
                                        bound_string(domain, row)
                                    } else {
                                        String::new()
                                    };
                                }
                            }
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

                    ui.text(&format!(
                        "{}(x) - {}",
                        NAMES[function.min(MAX_FUNCS - 1)],
                        s.options
                    ))
                    .font(Font::TitleStrong);
                    let labels = [s.show_graph, s.auto_domain, "Xmin", "Xmax", s.follow];
                    for index in 0..5 {
                        let active = index == row;
                        let value = match index {
                            0 => String::from(if visible { s.yes } else { s.no }),
                            1 => String::from(if domain.is_none() { s.yes } else { s.no }),
                            2 => {
                                if domain.is_none() {
                                    String::from("-∞")
                                } else if active {
                                    format!("{}|", buffer)
                                } else {
                                    match domain {
                                        Some((min, _)) => fmt_num(min),
                                        None => String::new(),
                                    }
                                }
                            }
                            3 => {
                                if domain.is_none() {
                                    String::from("+∞")
                                } else if active {
                                    format!("{}|", buffer)
                                } else {
                                    match domain {
                                        Some((_, max)) => fmt_num(max),
                                        None => String::new(),
                                    }
                                }
                            }
                            _ => String::new(),
                        };
                        ui.row()
                            .background(if active { theme.track } else { theme.surface })
                            .radius(8)
                            .padding(8, 4)
                            .gap(8)
                            .align(Align::Center)
                            .show(|ui| {
                                ui.text(labels[index])
                                    .font(Font::SmallStrong)
                                    .color(theme.secondary)
                                    .grow(1);
                                ui.text(&value)
                                    .font(Font::BodyStrong)
                                    .color(if active { theme.accent } else { theme.text });
                            });
                    }
                });
            apply_bound(&mut domain, row, &buffer);
            normalize_domain(&mut domain);
            if let Some(f) = state.functions.get_mut(function) {
                f.visible = visible;
                f.domain = domain;
            }
            if follow {
                let valid = state
                    .functions
                    .get(function)
                    .is_some_and(|f| f.valid && !f.text.trim().is_empty());
                if valid {
                    if let Some(f) = state.functions.get_mut(function) {
                        f.visible = true;
                    }
                    state.tab = Tab::Graph;
                    state.trace = true;
                    state.trace_follow = true;
                    state.trace_function = function;
                    let domain = state.functions.get(function).and_then(|f| f.domain);
                    let mut x = 0.0;
                    if !(x > state.xmin && x < state.xmax) {
                        x = (state.xmin + state.xmax) / 2.0;
                    }
                    if let Some((min, max)) = domain {
                        if x < min || x > max {
                            x = (min + max) / 2.0;
                        }
                    }
                    state.trace_x = x;
                    state.trace_y = curve_value(state, function, angle_mode()).unwrap_or(0.0);
                    ensure_visible(state);
                    return;
                }
            }
            if !close {
                state.modal = Modal::FunctionOptions {
                    function,
                    row,
                    buffer,
                };
            }
        }
    }
}
