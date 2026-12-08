// SPDX-License-Identifier: GPL-3.0-only
//! Sequences: edit, tabulate and plot explicit and recursive sequences.

#![no_std]

extern crate alloc;

mod strings;

use alloc::{
    boxed::Box,
    format,
    string::{String, ToString},
    vec::Vec,
};
use graphite_ui::{Align, Command, Font, Icon, Shape, Ui, color::*, text_size};
use librecalc_abi::{Key, Rect};
use librecalc_math::{Arena, CompiledFn, MathContext};

librecalc_abi::app!(
    strings::APP_NAMES,
    main,
    graphite_ui::app_icon(Icon::ChartSpline, VIOLET_500),
    EXAM
);

const MAX_SEQUENCES: usize = 4;
const MAX_EXPR: usize = 64;
const TABLE_VISIBLE: usize = 7;
const TABLE_MAX_ROWS: i32 = 1000;
const PLOT_W: i16 = 300;
const PLOT_H: i16 = 150;
const COLORS: [u16; MAX_SEQUENCES] = [SKY_400, EMERALD_600, ROSE_500, VIOLET_500];
const NAMES: [&str; MAX_SEQUENCES] = ["U", "V", "W", "X"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum SequenceKind {
    Explicit,
    Recursive1,
    Recursive2,
}

impl SequenceKind {
    fn equation(self, name: &str, expression: &str) -> String {
        match self {
            Self::Explicit => format!("{}n = {}", name, expression),
            Self::Recursive1 => format!("{}n+1 = {}", name, expression),
            Self::Recursive2 => format!("{}n+2 = {}", name, expression),
        }
    }
}

struct Sequence {
    kind: SequenceKind,
    text: String,
    initial: [f64; 2],
    compiled: Option<CompiledFn>,
    valid: bool,
    visible: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Expressions,
    Graph,
    Table,
}

enum Modal {
    None,
    AddKind(usize),
    ConfirmDelete {
        sequence: usize,
        selected: usize,
    },
    Options {
        sequence: usize,
        row: usize,
    },
    Initials {
        sequence: usize,
        field: usize,
        buffer: String,
    },
    TableSettings {
        field: usize,
        start: String,
        end: String,
    },
}

struct State {
    tab: Tab,
    selected: usize,
    sequences: Vec<Sequence>,
    editing: bool,
    cursor: usize,
    dirty: bool,
    modal: Modal,
    table_start: i32,
    table_end: i32,
    table_offset: i32,
    table_row: i32,
    table_column: usize,
    xmin: f64,
    xmax: f64,
    ymin: f64,
    ymax: f64,
    graph_auto: bool,
    trace: bool,
    trace_n: i32,
    trace_sequence: usize,
    ctx: MathContext,
    _arena: Box<Arena>,
}

fn main() -> u32 {
    let mut arena = Box::new(Arena::new());
    let arena_ptr: *mut Arena = &mut *arena;
    let ctx = MathContext {
        arena_ptr,
        vars: [librecalc_math::Scalar::Rational(0, 1); 26],
        ans: librecalc_math::Scalar::Rational(0, 1),
        cas_hook: None,
    };
    let mut state = Box::new(State {
        tab: Tab::Expressions,
        selected: 0,
        sequences: Vec::new(),
        editing: false,
        cursor: 0,
        dirty: false,
        modal: Modal::None,
        table_start: 0,
        table_end: 20,
        table_offset: 0,
        table_row: 0,
        table_column: 0,
        xmin: 0.0,
        xmax: 20.0,
        ymin: -5.0,
        ymax: 5.0,
        graph_auto: true,
        trace: false,
        trace_n: 0,
        trace_sequence: 0,
        ctx,
        _arena: arena,
    });
    graphite_ui::run(|ui| render(ui, &mut *state))
}

fn sequence_text(kind: SequenceKind) -> &'static str {
    match kind {
        SequenceKind::Explicit => "",
        SequenceKind::Recursive1 => "Un",
        SequenceKind::Recursive2 => "Un+Unm1",
    }
}

fn sequence_name(index: usize) -> &'static str {
    NAMES.get(index).copied().unwrap_or("?")
}

fn sequence_initial_label(index: usize, field: usize) -> String {
    let suffix = match field {
        0 => "₀",
        1 => "₁",
        2 => "₂",
        _ => "",
    };
    format!("{}{}", sequence_name(index), suffix)
}

fn add_sequence(state: &mut State, kind: SequenceKind) {
    if state.sequences.len() >= MAX_SEQUENCES {
        return;
    }
    state.sequences.push(Sequence {
        kind,
        text: String::from(sequence_text(kind)),
        initial: [1.0, 1.0],
        compiled: None,
        valid: false,
        visible: true,
    });
    state.selected = state.sequences.len() - 1;
    state.editing = true;
    state.cursor = state.sequences[state.selected].text.len();
    state.dirty = true;
    state.graph_auto = true;
}

fn remove_sequence(state: &mut State, index: usize) {
    if index >= state.sequences.len() {
        return;
    }
    state.sequences.remove(index);
    if state.selected > index {
        state.selected -= 1;
    } else {
        state.selected = state.selected.min(state.sequences.len());
    }
    state.trace = false;
    state.dirty = true;
    state.graph_auto = true;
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
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if sequence.text.len() + text.len() > MAX_EXPR || !sequence.text.is_char_boundary(cursor) {
        return;
    }
    sequence.text.insert_str(cursor, text);
    state.cursor = cursor + text.len();
    state.dirty = true;
    state.graph_auto = true;
}

fn type_at(state: &mut State, character: char) {
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if sequence.text.len() + character.len_utf8() > MAX_EXPR
        || !sequence.text.is_char_boundary(cursor)
    {
        return;
    }
    sequence.text.insert(cursor, character);
    state.cursor = cursor + character.len_utf8();
    state.dirty = true;
    state.graph_auto = true;
}

fn backspace_at(state: &mut State) {
    let Some(sequence) = state.sequences.get_mut(state.selected) else {
        return;
    };
    let cursor = state.cursor.min(sequence.text.len());
    if cursor == 0 {
        return;
    }
    let start = move_left(&sequence.text, cursor);
    sequence.text.remove(start);
    state.cursor = start;
    state.dirty = true;
    state.graph_auto = true;
}

fn handle_editing(ui: &mut Ui, state: &mut State) {
    if state.selected >= state.sequences.len() {
        state.editing = false;
        return;
    }
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.editing = false;
        return;
    }
    let length = state.sequences[state.selected].text.len();
    state.cursor = state.cursor.min(length);
    if ui.take(Key::Left) {
        state.cursor = move_left(&state.sequences[state.selected].text, state.cursor);
    }
    if ui.take(Key::Right) {
        state.cursor = move_right(&state.sequences[state.selected].text, state.cursor);
    }
    if ui.take(Key::Backspace) {
        backspace_at(state);
    }

    let shift = ui.held(Key::ShiftOn);
    if ui.take(Key::Sin) {
        insert_at(state, if shift { "asin(" } else { "sin(" });
    }
    if ui.take(Key::Cos) {
        insert_at(state, if shift { "acos(" } else { "cos(" });
    }
    if ui.take(Key::Tan) {
        insert_at(state, if shift { "atan(" } else { "tan(" });
    }
    if ui.take(Key::Ln) {
        insert_at(state, if shift { "exp(" } else { "ln(" });
    }
    if ui.take(Key::Sqrt) {
        insert_at(state, if shift { "^0.5" } else { "sqrt(" });
    }
    if ui.take(Key::Square) {
        insert_at(state, "^2");
    }
    if ui.take(Key::XNT) {
        insert_at(state, "n");
    }
    while let Some(character) = ui.typed() {
        type_at(state, character);
    }
}

fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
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
    (digits > 0).then_some(sign * value / scale)
}

fn parse_integer(text: &str) -> Option<i32> {
    text.trim().parse().ok()
}

fn fmt_num(value: f64) -> String {
    if !value.is_finite() {
        return String::from("-");
    }
    let mut text = format!("{value:.5}");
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

fn normalize_sequence_expression(index: usize, text: &str) -> String {
    let name = sequence_name(index);
    let previous = format!("{}nm1", name);
    let current = format!("{}n", name);
    text.replace(&previous, "u_nm1").replace(&current, "u_n")
}

fn recompile(state: &mut State) {
    librecalc_math::reset_arena(&mut state.ctx);
    for (index, sequence) in state.sequences.iter_mut().enumerate() {
        sequence.compiled = None;
        sequence.valid = false;
        let text = normalize_sequence_expression(index, sequence.text.trim());
        if text.is_empty() {
            continue;
        }
        if let Ok(id) = librecalc_math::parse(&mut state.ctx, &text) {
            let mut compiled = CompiledFn::default();
            if librecalc_math::compile(&state.ctx, id, &mut compiled).is_ok() {
                sequence.compiled = Some(compiled);
                sequence.valid = true;
            }
        }
    }
    state.dirty = false;
    if state.graph_auto {
        auto_graph_bounds(state);
    }
}

fn sequence_value(state: &State, index: usize, n: i32) -> f64 {
    let Some(sequence) = state.sequences.get(index) else {
        return f64::NAN;
    };
    let Some(compiled) = sequence.compiled.as_ref() else {
        return f64::NAN;
    };
    match sequence.kind {
        SequenceKind::Explicit => librecalc_math::run_seq(&state.ctx, compiled, 0.0, 0.0, n),
        SequenceKind::Recursive1 => {
            if n < 0 {
                return f64::NAN;
            }
            let mut current = sequence.initial[0];
            for step in 1..=n {
                let next = librecalc_math::run_seq(&state.ctx, compiled, current, 0.0, step);
                current = next;
            }
            current
        }
        SequenceKind::Recursive2 => {
            if n < 0 {
                return f64::NAN;
            }
            if n == 0 {
                return sequence.initial[0];
            }
            let (mut previous, mut current) = (sequence.initial[0], sequence.initial[1]);
            for step in 2..=n {
                let next = librecalc_math::run_seq(&state.ctx, compiled, current, previous, step);
                previous = current;
                current = next;
            }
            current
        }
    }
}

fn table_rows(state: &State) -> i32 {
    (state.table_end - state.table_start + 1).clamp(1, TABLE_MAX_ROWS)
}

fn normalize_table(state: &mut State) {
    if state.table_end < state.table_start {
        core::mem::swap(&mut state.table_start, &mut state.table_end);
    }
    let last_row = table_rows(state) - 1;
    state.table_row = state.table_row.clamp(0, last_row.max(0));
    state.table_offset = state
        .table_offset
        .clamp(0, (table_rows(state) - TABLE_VISIBLE as i32).max(0));
    ensure_table_cursor_visible(state);
}

fn ensure_table_cursor_visible(state: &mut State) {
    let visible = TABLE_VISIBLE as i32;
    if state.table_row < state.table_offset {
        state.table_offset = state.table_row;
    } else if state.table_row >= state.table_offset + visible {
        state.table_offset = state.table_row - visible + 1;
    }
    state.table_offset = state
        .table_offset
        .clamp(0, (table_rows(state) - visible).max(0));
}

fn zoom(state: &mut State, factor: f64) {
    let cx = (state.xmin + state.xmax) / 2.0;
    let cy = (state.ymin + state.ymax) / 2.0;
    let width = (state.xmax - state.xmin) * factor / 2.0;
    let height = (state.ymax - state.ymin) * factor / 2.0;
    if width > 1e-6 && width < 1e9 {
        state.xmin = cx - width;
        state.xmax = cx + width;
    }
    if height > 1e-6 && height < 1e9 {
        state.ymin = cy - height;
        state.ymax = cy + height;
    }
}

fn auto_graph_bounds(state: &mut State) {
    state.xmin = state.table_start as f64;
    state.xmax = (state.table_start + table_rows(state) - 1) as f64;
    if state.xmax <= state.xmin {
        state.xmax = state.xmin + 1.0;
    }

    let last = state.table_start + table_rows(state) - 1;
    let mut ymin = f64::MAX;
    let mut ymax = -f64::MAX;
    let mut found = false;
    for index in 0..state.sequences.len() {
        let Some(sequence) = state.sequences.get(index) else {
            continue;
        };
        if !sequence.visible || !sequence.valid {
            continue;
        }
        for n in state.table_start..=last {
            let value = sequence_value(state, index, n);
            if value.is_finite() {
                ymin = ymin.min(value);
                ymax = ymax.max(value);
                found = true;
            }
        }
    }
    if found && ymin.is_finite() && ymax.is_finite() && ymax >= ymin {
        let span = ymax - ymin;
        let padding = if span.is_finite() && span > 1e-9 {
            span * 0.12
        } else {
            (ymin.abs() * 0.12).max(1.0)
        };
        if padding.is_finite() && (ymin - padding).is_finite() && (ymax + padding).is_finite() {
            state.ymin = ymin - padding;
            state.ymax = ymax + padding;
        } else {
            state.ymin = -5.0;
            state.ymax = 5.0;
        }
    } else {
        state.ymin = -5.0;
        state.ymax = 5.0;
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

fn abs_num(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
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

fn reset_graph(state: &mut State) {
    state.graph_auto = true;
    auto_graph_bounds(state);
}

fn set_tab(state: &mut State, tab: Tab) {
    let changed = state.tab != tab;
    state.tab = tab;
    if tab != Tab::Graph {
        state.trace = false;
    }
    if changed && tab == Tab::Graph && state.graph_auto {
        auto_graph_bounds(state);
    }
}

fn enter_trace(state: &mut State) {
    let last = state.table_start + table_rows(state) - 1;
    for n in state.table_start..=last {
        for index in 0..state.sequences.len() {
            let Some(sequence) = state.sequences.get(index) else {
                continue;
            };
            if sequence.visible && sequence.valid && sequence_value(state, index, n).is_finite() {
                state.trace = true;
                state.trace_n = n;
                state.trace_sequence = index;
                return;
            }
        }
    }
}

fn switch_trace_sequence(state: &mut State, direction: isize) {
    let count = state.sequences.len();
    if count == 0 {
        return;
    }
    for step in 1..=count {
        let candidate = if direction < 0 {
            (state.trace_sequence + count - step) % count
        } else {
            (state.trace_sequence + step) % count
        };
        let Some(sequence) = state.sequences.get(candidate) else {
            continue;
        };
        if sequence.visible && sequence.valid {
            state.trace_sequence = candidate;
            return;
        }
    }
}

fn handle_trace(ui: &mut Ui, state: &mut State) {
    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
        state.trace = false;
        return;
    }
    if ui.take(Key::Left) {
        state.trace_n = state.trace_n.saturating_sub(1);
    }
    if ui.take(Key::Right) {
        state.trace_n = state.trace_n.saturating_add(1);
    }
    if ui.take(Key::Up) {
        switch_trace_sequence(state, -1);
    }
    if ui.take(Key::Down) {
        switch_trace_sequence(state, 1);
    }
    follow_trace(state);
}

fn follow_trace(state: &mut State) {
    let n = state.trace_n as f64;
    let width = (state.xmax - state.xmin).max(1.0);
    if n < state.xmin {
        let shift = n - state.xmin - width * 0.1;
        state.xmin += shift;
        state.xmax += shift;
    } else if n > state.xmax {
        let shift = n - state.xmax + width * 0.1;
        state.xmin += shift;
        state.xmax += shift;
    }

    let value = sequence_value(state, state.trace_sequence, state.trace_n);
    if !value.is_finite() || (state.ymin..=state.ymax).contains(&value) {
        return;
    }
    let height = (state.ymax - state.ymin).max(1.0);
    state.ymin = value - height / 2.0;
    state.ymax = value + height / 2.0;
}

fn floor_i(value: f64) -> i32 {
    let integer = value as i32;
    if value < integer as f64 {
        integer - 1
    } else {
        integer
    }
}

fn ceil_i(value: f64) -> i32 {
    -floor_i(-value)
}

fn handle_keys(ui: &mut Ui, state: &mut State) {
    if !matches!(state.modal, Modal::None) {
        return;
    }
    if state.editing {
        handle_editing(ui, state);
        return;
    }
    if state.tab == Tab::Graph && state.trace {
        handle_trace(ui, state);
        return;
    }
    if ui.take(Key::Back) {
        if state.tab != Tab::Expressions {
            set_tab(state, Tab::Expressions);
        } else {
            ui.exit(0);
        }
        return;
    }

    let shift = ui.held(Key::ShiftOn);
    let left = ui.take(Key::Left);
    let right = ui.take(Key::Right);
    let up = ui.take(Key::Up);
    let down = ui.take(Key::Down);

    if state.tab == Tab::Table {
        if shift {
            if left {
                set_tab(state, Tab::Graph);
            }
            if right {
                set_tab(state, Tab::Expressions);
            }
            return;
        }

        let last_row = table_rows(state).saturating_sub(1);
        let last_column = state.sequences.len();
        if up {
            state.table_row = state.table_row.saturating_sub(1);
        }
        if down {
            state.table_row = (state.table_row + 1).min(last_row);
        }
        if left {
            state.table_column = state.table_column.saturating_sub(1);
        }
        if right {
            state.table_column = (state.table_column + 1).min(last_column);
        }
        ensure_table_cursor_visible(state);
        if ui.take(Key::OK) || ui.take(Key::EXE) {
            state.modal = Modal::TableSettings {
                field: 0,
                start: state.table_start.to_string(),
                end: state.table_end.to_string(),
            };
        }
        return;
    }

    if state.tab == Tab::Graph && shift {
        let moved = left || right || up || down;
        let dx = (state.xmax - state.xmin) * 0.08;
        let dy = (state.ymax - state.ymin) * 0.08;
        if moved {
            state.graph_auto = false;
        }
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
            let tab = match state.tab {
                Tab::Expressions => Tab::Table,
                Tab::Graph => Tab::Expressions,
                Tab::Table => Tab::Graph,
            };
            set_tab(state, tab);
        }
        if right {
            let tab = match state.tab {
                Tab::Expressions => Tab::Graph,
                Tab::Graph => Tab::Table,
                Tab::Table => Tab::Expressions,
            };
            set_tab(state, tab);
        }
        match state.tab {
            Tab::Expressions => {
                let max = if state.sequences.len() < MAX_SEQUENCES {
                    state.sequences.len()
                } else {
                    state.sequences.len().saturating_sub(1)
                };
                state.selected = state.selected.min(max);
                if up {
                    state.selected = state.selected.saturating_sub(1);
                }
                if down {
                    state.selected = (state.selected + 1).min(max);
                }
            }
            Tab::Table => {}
            Tab::Graph => {}
        }
    }

    if state.tab == Tab::Graph {
        if !shift && down {
            enter_trace(state);
            if state.trace {
                return;
            }
        }
        if ui.take(Key::Plus) {
            state.graph_auto = false;
            zoom(state, 0.75);
        }
        if ui.take(Key::Minus) {
            state.graph_auto = false;
            zoom(state, 1.0 / 0.75);
        }
        if ui.take(Key::OK) || ui.take(Key::EXE) {
            reset_graph(state);
        }
        return;
    }
    if ui.take(Key::Toolbox) && state.sequences.len() < MAX_SEQUENCES {
        state.modal = Modal::AddKind(0);
        return;
    }
    if state.selected >= state.sequences.len() {
        if (ui.take(Key::OK) || ui.take(Key::EXE)) && state.sequences.len() < MAX_SEQUENCES {
            state.modal = Modal::AddKind(0);
        }
        return;
    }
    if ui.take(Key::Backspace) {
        state.modal = Modal::ConfirmDelete {
            sequence: state.selected,
            selected: 0,
        };
        return;
    }
    if ui.take(Key::OK) {
        state.editing = true;
        state.cursor = state.sequences[state.selected].text.len();
    } else if ui.take(Key::EXE) {
        state.modal = Modal::Options {
            sequence: state.selected,
            row: 0,
        };
    }
}

fn draw_tabs(ui: &mut Ui, state: &State, s: &strings::Strings) {
    let theme = ui.theme;
    let tabs = [
        (matches!(state.tab, Tab::Expressions), s.expressions),
        (matches!(state.tab, Tab::Graph), s.graph),
        (matches!(state.tab, Tab::Table), s.table),
    ];
    ui.row()
        .padding(10, 4)
        .gap(6)
        .align(Align::Center)
        .show(|ui| {
            for (active, label) in tabs {
                ui.row()
                    .background(if active { theme.accent } else { theme.surface })
                    .radius(8)
                    .padding(10, 4)
                    .show(|ui| {
                        ui.text(label).font(Font::SmallStrong).color(if active {
                            theme.background
                        } else {
                            theme.secondary
                        });
                    });
            }
        });
}

fn draw_expressions(ui: &mut Ui, state: &State, s: &strings::Strings) {
    let theme = ui.theme;
    ui.column()
        .scroll()
        .grow(1)
        .padding(8, 4)
        .gap(4)
        .show(|ui| {
            if state.sequences.is_empty() {
                ui.text(s.empty)
                    .font(Font::BodyStrong)
                    .color(theme.secondary);
                ui.text(s.add_hint).font(Font::Small).color(theme.secondary);
            }
            for (index, sequence) in state.sequences.iter().enumerate() {
                let selected = state.selected == index;
                let mut expression = sequence.text.clone();
                if selected && state.editing {
                    let cursor = state.cursor.min(expression.len());
                    if expression.is_char_boundary(cursor) {
                        expression.insert(cursor, '|');
                    }
                }
                let equation = sequence.kind.equation(sequence_name(index), &expression);
                ui.row()
                    .background(if selected { theme.track } else { theme.surface })
                    .radius(8)
                    .padding(8, 5)
                    .gap(8)
                    .align(Align::Center)
                    .show(|ui| {
                        ui.column()
                            .width(8)
                            .height(8)
                            .radius(4)
                            .background(COLORS[index])
                            .show(|_| {});
                        ui.column().grow(1).gap(2).show(|ui| {
                            ui.text(&equation)
                                .font(Font::BodyStrong)
                                .color(if selected { theme.accent } else { theme.text });
                            if sequence.kind == SequenceKind::Explicit {
                                ui.text(s.explicit).font(Font::Small).color(theme.secondary);
                            } else {
                                let initial_0 = format!(
                                    "{} = {}",
                                    sequence_initial_label(index, 0),
                                    fmt_num(sequence.initial[0])
                                );
                                ui.text(&initial_0).font(Font::BodyStrong).color(theme.text);
                                if sequence.kind == SequenceKind::Recursive2 {
                                    let initial_1 = format!(
                                        "{} = {}",
                                        sequence_initial_label(index, 1),
                                        fmt_num(sequence.initial[1])
                                    );
                                    ui.text(&initial_1).font(Font::BodyStrong).color(theme.text);
                                }
                            }
                        });
                        if !sequence.valid && !sequence.text.trim().is_empty() {
                            ui.text("!").font(Font::BodyStrong).color(ROSE_500);
                        }
                    });
            }
            if state.sequences.len() < MAX_SEQUENCES {
                let selected = state.selected >= state.sequences.len();
                ui.row()
                    .background(if selected { theme.track } else { theme.surface })
                    .radius(8)
                    .padding(8, 5)
                    .gap(8)
                    .show(|ui| {
                        ui.text("+").font(Font::TitleStrong).color(theme.accent);
                        ui.text(s.add_sequence).font(Font::BodyStrong);
                    });
            }
        });
}

fn draw_table(ui: &mut Ui, state: &State, s: &strings::Strings) {
    let theme = ui.theme;
    let start = state.table_start + state.table_offset;
    let end = state.table_end.min(start + TABLE_VISIBLE as i32 - 1);
    ui.column().grow(1).padding(8, 4).gap(3).show(|ui| {
        ui.row().gap(2).show(|ui| {
            ui.row()
                .width(42)
                .background(theme.track)
                .radius(4)
                .padding(5, 3)
                .show(|ui| {
                    ui.text("n").font(Font::SmallStrong);
                });
            for index in 0..state.sequences.len() {
                ui.row()
                    .background(theme.track)
                    .radius(4)
                    .padding(5, 3)
                    .grow(1)
                    .show(|ui| {
                        ui.text(sequence_name(index)).font(Font::SmallStrong);
                    });
            }
        });
        for n in start..=end {
            let row = n - state.table_start;
            ui.row().gap(2).show(|ui| {
                let row_background = if row % 2 == 0 {
                    theme.surface
                } else {
                    theme.background
                };
                let n_background = if state.table_column == 0 && state.table_row == row {
                    theme.track
                } else {
                    row_background
                };
                ui.row()
                    .width(42)
                    .background(n_background)
                    .radius(4)
                    .padding(5, 3)
                    .show(|ui| {
                        ui.text(&n.to_string()).font(Font::SmallStrong);
                    });
                for index in 0..state.sequences.len() {
                    let value = sequence_value(state, index, n);
                    let background = if state.table_column == index + 1 && state.table_row == row {
                        theme.track
                    } else {
                        row_background
                    };
                    ui.row()
                        .background(background)
                        .radius(4)
                        .padding(5, 3)
                        .grow(1)
                        .show(|ui| {
                            ui.text(&fmt_num(value)).font(Font::Small);
                        });
                }
            });
        }
        if state.sequences.is_empty() {
            ui.text(s.no_values)
                .font(Font::Small)
                .color(theme.secondary);
        }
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

fn x_to_px(x: f64, state: &State) -> i16 {
    (((x - state.xmin) / (state.xmax - state.xmin)) * f64::from(PLOT_W)) as i16
}

fn y_to_px(y: f64, state: &State) -> i16 {
    (((state.ymax - y) / (state.ymax - state.ymin)) * f64::from(PLOT_H)) as i16
}

fn draw_graph(ui: &mut Ui, state: &State, s: &strings::Strings) {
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

    let x0_visible = state.xmin <= 0.0 && 0.0 <= state.xmax;
    let y0_visible = state.ymin <= 0.0 && 0.0 <= state.ymax;
    let x_step = nice_step((state.xmax - state.xmin) / 8.0);
    let y_step = nice_step((state.ymax - state.ymin) / 5.0);

    // Keep the grid readable: round steps to 1/2/5 multiples and label each axis.
    let first = (state.xmin / x_step) as i64;
    let mut x = first as f64 * x_step;
    if x < state.xmin {
        x += x_step;
    }
    let mut count = 0;
    while x <= state.xmax && count < 64 {
        let px = x_to_px(x, state);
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
        if abs_num(x) > x_step * 1e-6 {
            let label = fmt_num(x);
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
        x += x_step;
        count += 1;
    }

    let first = (state.ymin / y_step) as i64;
    let mut y = first as f64 * y_step;
    if y < state.ymin {
        y += y_step;
    }
    count = 0;
    while y <= state.ymax && count < 64 {
        let py = y_to_px(y, state);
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
        if abs_num(y) > y_step * 1e-6 {
            let label = fmt_num(y);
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
        y += y_step;
        count += 1;
    }

    // Draw the two axes above the grid so their origin remains visible.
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

    let first = ceil_i(state.xmin);
    let last = floor_i(state.xmax);
    for (index, sequence) in state.sequences.iter().enumerate() {
        if !sequence.visible || !sequence.valid {
            continue;
        }
        let mut previous: Option<(i16, i16)> = None;
        for n in first..=last {
            let value = sequence_value(state, index, n);
            if !value.is_finite() {
                previous = None;
                continue;
            }
            let point = (x_to_px(n as f64, state), y_to_px(value, state));
            if let Some((from_x, from_y)) = previous {
                if (from_y - point.1).abs() <= PLOT_H {
                    // A horizontal segment makes constant sequences visibly constant;
                    // the short vertical part keeps jumps readable for recurrences.
                    shapes.push(fill(
                        Rect {
                            x: from_x.min(point.0),
                            y: point.1 - 1,
                            width: (from_x - point.0).abs() + 3,
                            height: 3,
                        },
                        COLORS[index],
                        255,
                    ));
                    if from_y != point.1 {
                        shapes.push(fill(
                            Rect {
                                x: point.0 - 1,
                                y: from_y.min(point.1),
                                width: 3,
                                height: (from_y - point.1).abs() + 1,
                            },
                            COLORS[index],
                            255,
                        ));
                    }
                }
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
        }
    }

    let info = if state.trace {
        let value = sequence_value(state, state.trace_sequence, state.trace_n);
        format!(
            "Suivi : {}{} = {}",
            sequence_name(state.trace_sequence),
            state.trace_n,
            fmt_num(value)
        )
    } else {
        format!(
            "n: {} .. {}    y: {} .. {}",
            fmt_num(state.xmin),
            fmt_num(state.xmax),
            fmt_num(state.ymin),
            fmt_num(state.ymax)
        )
    };
    if state.trace {
        let n = state.trace_n as f64;
        let value = sequence_value(state, state.trace_sequence, state.trace_n);
        if value.is_finite() {
            let px = x_to_px(n, state);
            let py = y_to_px(value, state);
            shapes.push(fill(
                Rect {
                    x: px,
                    y: 0,
                    width: 1,
                    height: PLOT_H,
                },
                theme.accent,
                160,
            ));
            shapes.push(fill(
                Rect {
                    x: 0,
                    y: py,
                    width: PLOT_W,
                    height: 1,
                },
                theme.accent,
                160,
            ));
            shapes.push(fill(
                Rect {
                    x: px - 4,
                    y: py - 4,
                    width: 9,
                    height: 9,
                },
                COLORS[state.trace_sequence.min(MAX_SEQUENCES - 1)],
                255,
            ));
        }
    }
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
                ui.text(s.no_values)
                    .font(Font::Small)
                    .color(theme.secondary);
            } else {
                ui.text(&info).font(Font::Small).color(theme.secondary);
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
                            ui.text(sequence_name(index)).font(Font::SmallStrong).color(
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
        });
}

fn draw_modal(ui: &mut Ui, state: &mut State, s: &strings::Strings) {
    let theme = ui.theme;
    let modal = core::mem::replace(&mut state.modal, Modal::None);
    match modal {
        Modal::None => {}
        Modal::AddKind(mut selected) => {
            let labels = [s.explicit, s.recursive_1, s.recursive_2];
            let mut chosen = false;
            let mut close = false;
            ui.overlay(Align::Center)
                .width(280)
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
                    if ui.take(Key::Down) {
                        selected = (selected + 1).min(labels.len() - 1);
                    }
                    if ui.take(Key::OK) || ui.take(Key::EXE) {
                        chosen = true;
                    }
                    ui.text(s.add_sequence).font(Font::TitleStrong);
                    for (index, label) in labels.iter().enumerate() {
                        ui.row()
                            .background(if index == selected {
                                theme.accent
                            } else {
                                theme.track
                            })
                            .radius(8)
                            .padding(8, 5)
                            .show(|ui| {
                                ui.text(label)
                                    .font(Font::BodyStrong)
                                    .color(if index == selected {
                                        theme.background
                                    } else {
                                        theme.text
                                    });
                            });
                    }
                });
            if chosen {
                let kind = match selected {
                    1 => SequenceKind::Recursive1,
                    2 => SequenceKind::Recursive2,
                    _ => SequenceKind::Explicit,
                };
                add_sequence(state, kind);
            } else if !close {
                state.modal = Modal::AddKind(selected);
            }
        }
        Modal::ConfirmDelete {
            sequence,
            mut selected,
        } => {
            if sequence >= state.sequences.len() {
                return;
            }
            let title = format!("{} {} ?", s.delete, sequence_name(sequence));
            let labels = [s.cancel, s.delete];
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
                    if ui.take(Key::Up) || ui.take(Key::Left) {
                        selected = selected.saturating_sub(1);
                    }
                    if ui.take(Key::Down) || ui.take(Key::Right) {
                        selected = (selected + 1).min(labels.len() - 1);
                    }
                    if ui.take(Key::OK) || ui.take(Key::EXE) {
                        chosen = true;
                    }
                    ui.text(&title).font(Font::TitleStrong);
                    for (index, label) in labels.iter().enumerate() {
                        ui.row()
                            .background(if index == selected {
                                theme.accent
                            } else {
                                theme.track
                            })
                            .radius(8)
                            .padding(8, 5)
                            .show(|ui| {
                                ui.text(label)
                                    .font(Font::BodyStrong)
                                    .color(if index == selected {
                                        theme.background
                                    } else {
                                        theme.text
                                    });
                            });
                    }
                });
            if chosen {
                if selected == 1 {
                    remove_sequence(state, sequence);
                }
            } else if !close {
                state.modal = Modal::ConfirmDelete { sequence, selected };
            }
        }
        Modal::Options { sequence, mut row } => {
            let Some(current) = state.sequences.get(sequence) else {
                return;
            };
            let kind = current.kind;
            let visible = current.visible;
            let initial_0 = sequence_initial_label(sequence, 0);
            let initial_1 = sequence_initial_label(sequence, 1);
            let mut labels = [
                s.show,
                s.edit,
                initial_0.as_str(),
                initial_1.as_str(),
                s.delete,
            ];
            labels[0] = if visible { s.hide } else { s.show };
            let count = match kind {
                SequenceKind::Explicit => 3,
                SequenceKind::Recursive1 => 4,
                SequenceKind::Recursive2 => 5,
            };
            row = row.min(count - 1);
            let title = format!("{} - {}", sequence_name(sequence), s.options);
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
                        row = row.saturating_sub(1);
                    }
                    if ui.take(Key::Down) {
                        row = (row + 1).min(count - 1);
                    }
                    if ui.take(Key::OK) || ui.take(Key::EXE) {
                        chosen = true;
                    }
                    ui.text(&title).font(Font::TitleStrong);
                    for (index, label) in labels[..count].iter().enumerate() {
                        ui.row()
                            .background(if index == row {
                                theme.accent
                            } else {
                                theme.track
                            })
                            .radius(8)
                            .padding(8, 5)
                            .show(|ui| {
                                ui.text(label)
                                    .font(Font::BodyStrong)
                                    .color(if index == row {
                                        theme.background
                                    } else {
                                        theme.text
                                    });
                            });
                    }
                });
            if chosen {
                let delete_row = count - 1;
                match row {
                    0 => {
                        state.sequences[sequence].visible = !visible;
                        state.graph_auto = true;
                    }
                    1 => {
                        state.selected = sequence;
                        state.cursor = state.sequences[sequence].text.len();
                        state.editing = true;
                    }
                    2 if kind != SequenceKind::Explicit => {
                        state.modal = Modal::Initials {
                            sequence,
                            field: 0,
                            buffer: fmt_num(state.sequences[sequence].initial[0]),
                        };
                    }
                    3 if kind == SequenceKind::Recursive2 => {
                        state.modal = Modal::Initials {
                            sequence,
                            field: 1,
                            buffer: fmt_num(state.sequences[sequence].initial[1]),
                        };
                    }
                    _ if row == delete_row => {
                        remove_sequence(state, sequence);
                    }
                    _ => {}
                }
            } else if !close {
                state.modal = Modal::Options { sequence, row };
            }
        }
        Modal::Initials {
            sequence,
            mut field,
            mut buffer,
        } => {
            let Some(kind) = state.sequences.get(sequence).map(|s| s.kind) else {
                return;
            };
            let fields = if kind == SequenceKind::Recursive2 {
                2
            } else {
                1
            };
            let mut close = false;
            let mut cancel = false;
            ui.overlay(Align::Center)
                .width(260)
                .background(theme.surface)
                .radius(14)
                .padding(12, 10)
                .gap(5)
                .show(|ui| {
                    if ui.take(Key::Back) {
                        cancel = true;
                    }
                    if ui.take(Key::OK) || ui.take(Key::EXE) {
                        close = true;
                    }
                    let previous = ui.take(Key::Up) || ui.take(Key::Left);
                    let next = ui.take(Key::Down) || ui.take(Key::Right);
                    if ui.take(Key::Backspace) {
                        buffer.pop();
                    }
                    while let Some(character) = ui.typed() {
                        if (character.is_ascii_digit() || matches!(character, '.' | '-' | '+'))
                            && buffer.len() < 16
                        {
                            buffer.push(character);
                        }
                    }
                    if previous || next {
                        if let Some(value) = parse_number(&buffer) {
                            state.sequences[sequence].initial[field] = value;
                        }
                        field = if previous {
                            field.saturating_sub(1)
                        } else {
                            (field + 1).min(fields - 1)
                        };
                        buffer = fmt_num(state.sequences[sequence].initial[field]);
                    }
                    ui.text(&sequence_initial_label(sequence, field))
                        .font(Font::TitleStrong)
                        .color(theme.accent);
                    ui.text(&format!("{}|", buffer))
                        .font(Font::TitleStrong)
                        .color(theme.text);
                });
            if close || cancel {
                if close {
                    if let Some(value) = parse_number(&buffer) {
                        state.sequences[sequence].initial[field] = value;
                    }
                    state.graph_auto = true;
                }
            } else {
                state.modal = Modal::Initials {
                    sequence,
                    field,
                    buffer,
                };
            }
        }
        Modal::TableSettings {
            mut field,
            mut start,
            mut end,
        } => {
            let mut close = false;
            let mut values = [start.clone(), end.clone()];
            ui.overlay(Align::Center)
                .width(260)
                .background(theme.surface)
                .radius(14)
                .padding(12, 10)
                .gap(5)
                .show(|ui| {
                    if ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE) {
                        close = true;
                    }
                    let previous = ui.take(Key::Up) || ui.take(Key::Left);
                    let next = ui.take(Key::Down) || ui.take(Key::Right);
                    if ui.take(Key::Backspace) {
                        values[field].pop();
                    }
                    while let Some(character) = ui.typed() {
                        if (character.is_ascii_digit() || matches!(character, '-'))
                            && values[field].len() < 8
                        {
                            values[field].push(character);
                        }
                    }
                    if previous || next {
                        field = if previous {
                            field.saturating_sub(1)
                        } else {
                            (field + 1).min(1)
                        };
                    }
                    start = values[0].clone();
                    end = values[1].clone();
                    ui.text(s.table_settings).font(Font::TitleStrong);
                    for (index, (label, value)) in [(s.n_start, &values[0]), (s.n_end, &values[1])]
                        .iter()
                        .enumerate()
                    {
                        ui.row()
                            .background(if field == index {
                                theme.track
                            } else {
                                theme.surface
                            })
                            .radius(8)
                            .padding(8, 4)
                            .show(|ui| {
                                ui.text(label).font(Font::SmallStrong).grow(1);
                                let display = if field == index {
                                    format!("{}|", value)
                                } else {
                                    (*value).clone()
                                };
                                ui.text(&display).font(Font::BodyStrong);
                            });
                    }
                });
            if close {
                if let (Some(new_start), Some(new_end)) =
                    (parse_integer(&start), parse_integer(&end))
                {
                    state.table_start = new_start;
                    state.table_end = new_end;
                    state.table_row = 0;
                    state.table_column = 0;
                    state.table_offset = 0;
                    normalize_table(state);
                    reset_graph(state);
                }
            } else {
                state.modal = Modal::TableSettings { field, start, end };
            }
        }
    }
}

fn render(ui: &mut Ui, state: &mut State) {
    handle_keys(ui, state);
    if state.dirty {
        recompile(state);
    }
    let s = strings::get();
    ui.status_bar(s.app_name);
    draw_tabs(ui, state, s);
    match state.tab {
        Tab::Expressions => draw_expressions(ui, state, s),
        Tab::Graph => draw_graph(ui, state, s),
        Tab::Table => draw_table(ui, state, s),
    }
    match state.tab {
        Tab::Expressions => {
            if state.editing {
                ui.hints(&[("OK", s.validate)]);
            } else if state.selected < state.sequences.len() {
                ui.hints(&[
                    ("OK", s.edit),
                    ("EXE", s.options),
                    ("Del", s.delete),
                    ("Back", s.quit),
                ]);
            } else {
                ui.hints(&[("OK", s.add_sequence), ("Back", s.quit)]);
            }
        }
        Tab::Graph => {
            if state.trace {
                ui.hints(&[("Arrows", s.pan), ("OK", s.back), ("Back", s.back)]);
            } else {
                ui.hints(&[("Down", "Suivre"), ("+/-", s.zoom), ("Back", s.back)]);
            }
        }
        Tab::Table => ui.hints(&[
            ("Arrows", s.pan),
            ("OK", s.table_settings),
            ("Back", s.back),
        ]),
    }
    draw_modal(ui, state, s);
}
