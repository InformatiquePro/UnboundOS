// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec;
use alloc::vec::Vec;
use core::fmt::Write;

use graphite_ui::{Command, Shape, Ui};
use heapless::String;
use librecalc_abi::{Key, Rect};
use librecalc_math::AngleMode;

use crate::app::{CalculatorApp, Modal};
use crate::editor::{self, Item, Style};
use crate::history::{Calculation, HistoryPart};
use crate::strings;

pub fn render(ui: &mut Ui, app: &mut CalculatorApp) {
    app.handle_keys(ui);
    let strings = strings::get();
    draw_status_bar(ui, app, strings.app_name);
    if app.modal == Modal::None {
        ui.focus = app
            .selection
            .map_or(app.history.len(), |selection| selection.row);
    }
    ui.column().grow(1).padding(6, 4).show(|ui| {
        ui.column().scroll().grow(1).gap(4).show(|ui| {
            ui.spacer();
            if app.history.is_empty() {
                ui.text(strings.empty_hint);
            }
            draw_history(ui, app);
            draw_input(ui, app);
        });
    });
    crate::modals::draw(ui, app);
}

fn draw_status_bar(ui: &mut Ui, app: &CalculatorApp, app_name: &str) {
    let angle = match app.evaluator.settings.angle {
        AngleMode::Rad => "RAD",
        AngleMode::Deg => "DEG",
        AngleMode::Grad => "GRAD",
    };
    let modifier = if ui.held(Key::ShiftOn) {
        "  SHIFT"
    } else if ui.held(Key::AlphaLock) {
        "  ALPHA"
    } else if ui.held(Key::AlphaOn) {
        "  alpha"
    } else {
        ""
    };
    let mut status = String::<40>::new();
    let _ = write!(status, "{app_name}  [{angle}]{modifier}");
    ui.status_bar(&status);
}

fn draw_history(ui: &mut Ui, app: &CalculatorApp) {
    let rise = ui.animate(if app.added { 100 } else { 0 }, 300);
    let rise = if app.added { rise } else { 100 - rise };
    for (index, calculation) in app.history.iter().enumerate() {
        let selection = app.selection.filter(|selection| selection.row == index);
        let (height, shapes) = history_card(ui, calculation, selection.map(|value| value.part));
        let shown = if index + 1 == app.history.len() {
            height * rise / 100
        } else {
            height
        };
        ui.shapes(308, shown, shapes).focusable();
    }
}

fn history_card(
    ui: &Ui,
    calculation: &Calculation,
    selected_part: Option<HistoryPart>,
) -> (i16, Vec<Command>) {
    let theme = ui.theme;
    let expression_color = if selected_part == Some(HistoryPart::Expression) {
        theme.focus_text
    } else {
        theme.text
    };
    let result_color = if selected_part == Some(HistoryPart::Result) {
        theme.focus_text
    } else {
        theme.text
    };
    let expression_style = math_style(theme, expression_color, true);
    let result_style = math_style(theme, result_color, false);
    let (expression_width, top, expression, _) = editor::draw(
        &editor::parse(&calculation.expression),
        None,
        &expression_style,
    );
    let result_row = result_row(calculation);
    let (result_width, bottom, result, _) = editor::draw(&result_row, None, &result_style);
    let height = top + bottom + 18;
    let card = Rect {
        x: 0,
        y: 0,
        width: 308,
        height,
    };
    let mut shapes = vec![Command {
        rect: card,
        clip: card,
        color: theme.surface,
        shape: Shape::Fill {
            radius: 10,
            alpha: 255,
        },
    }];
    if let Some(part) = selected_part {
        shapes.push(selection_background(
            part,
            expression_width,
            result_width,
            top,
            bottom,
            theme.focus,
            theme.focus_alpha,
        ));
    }
    shapes.extend(expression.into_iter().map(place(10, 8)));
    shapes.extend(
        result
            .into_iter()
            .map(place((298 - result_width).max(10), top + 10)),
    );
    if selected_part.is_some() {
        let dots_style = math_style(theme, theme.focus_text, false);
        let (_, _, dots, _) = editor::draw(&editor::parse("..."), None, &dots_style);
        shapes.extend(dots.into_iter().map(place(283, 5)));
    }
    (height, shapes)
}

fn result_row(calculation: &Calculation) -> editor::Row {
    let mut result = if calculation.is_error {
        calculation.exact.chars().map(Item::Char).collect()
    } else {
        editor::parse(&calculation.exact)
    };
    if !calculation.is_error
        && !calculation.decimal.is_empty()
        && calculation.decimal != calculation.exact
    {
        result.push(Item::Char('≈'));
        result.extend(editor::parse(&calculation.decimal));
    }
    result
}

fn selection_background(
    part: HistoryPart,
    expression_width: i16,
    result_width: i16,
    top: i16,
    bottom: i16,
    color: u16,
    alpha: u8,
) -> Command {
    let rect = match part {
        HistoryPart::Expression => Rect {
            x: 6,
            y: 4,
            width: (expression_width + 8).min(270),
            height: top + 8,
        },
        HistoryPart::Result => Rect {
            x: (294 - result_width).max(6),
            y: top + 6,
            width: (result_width + 8).min(288),
            height: bottom + 8,
        },
        HistoryPart::More => Rect {
            x: 277,
            y: 3,
            width: 25,
            height: 20,
        },
    };
    Command {
        rect,
        clip: rect,
        color,
        shape: Shape::Fill { radius: 6, alpha },
    }
}

fn place(x: i16, y: i16) -> impl Fn(Command) -> Command {
    move |mut shape| {
        shape.rect.x += x;
        shape.rect.y += y;
        shape
    }
}

fn math_style(theme: graphite_ui::Theme, text: u16, input: bool) -> Style {
    Style {
        text,
        faint: theme.secondary,
        accent: theme.accent,
        input,
    }
}

fn draw_input(ui: &mut Ui, app: &CalculatorApp) {
    let surface = ui.theme.surface;
    let style = math_style(ui.theme, ui.theme.text, true);
    ui.row()
        .focusable()
        .background(surface)
        .radius(10)
        .padding(10, 8)
        .show(|ui| {
            let (_, height, mut shapes, caret) = app.input.draw(&style);
            let scroll = (caret - 284).max(0);
            shapes.iter_mut().for_each(|shape| shape.rect.x -= scroll);
            ui.shapes(288, height, shapes);
        });
}
