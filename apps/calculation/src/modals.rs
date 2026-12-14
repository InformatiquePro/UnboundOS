// SPDX-License-Identifier: GPL-3.0-only

use core::fmt::Write;

use graphite_ui::{Align, Font, Ui};
use heapless::{String, Vec as FixedVec};
use librecalc_abi::Key;

use crate::app::{CalculatorApp, Modal};
use crate::formats::AlternativeForms;
use crate::{strings, toolbox};

pub fn draw(ui: &mut Ui, app: &mut CalculatorApp) {
    let strings = strings::get();
    match app.modal {
        Modal::None => {}
        Modal::ToolboxCategories => {
            ui.menu(strings.toolbox, &strings.toolbox_categories)
                .on_change(|picked| {
                    app.modal = picked.map_or(Modal::None, Modal::ToolboxItems);
                    if picked.is_some() {
                        ui.set_focus(0);
                    }
                });
        }
        Modal::ToolboxItems(category) => draw_toolbox_items(ui, app, category),
        Modal::Variables => draw_variables(ui, app),
        Modal::Details(row) => draw_details(ui, app, row),
    }
}

fn draw_toolbox_items(ui: &mut Ui, app: &mut CalculatorApp, category: usize) {
    let strings = strings::get();
    let snippets = toolbox::SNIPPETS[category];
    ui.menu(
        strings.toolbox_categories[category],
        strings.toolbox_items[category],
    )
    .on_change(|picked| {
        let Some(index) = picked else {
            app.modal = Modal::ToolboxCategories;
            ui.set_focus(0);
            return;
        };
        app.modal = Modal::None;
        let (snippet, back_steps) = snippets[index];
        app.insert(snippet);
        for _ in 0..back_steps {
            app.input.left();
        }
    });
}

fn draw_variables(ui: &mut Ui, app: &mut CalculatorApp) {
    const NAMES: [&str; 27] = [
        "Ans", "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q",
        "R", "S", "T", "U", "V", "W", "X", "Y", "Z",
    ];
    ui.menu(strings::get().variables, &NAMES)
        .on_change(|picked| {
            app.modal = Modal::None;
            if let Some(index) = picked {
                app.insert(NAMES[index]);
            }
        });
}

fn draw_details(ui: &mut Ui, app: &mut CalculatorApp, row: usize) {
    let Some(calculation) = app.history.get(row) else {
        app.modal = Modal::None;
        return;
    };
    let strings = strings::get();
    let forms = AlternativeForms::for_calculation(calculation);
    let mut lines = FixedVec::<String<96>, 4>::new();
    push_form(&mut lines, strings.decimal_label, forms.decimal.as_deref());
    push_form(
        &mut lines,
        strings.hexadecimal_label,
        forms.hexadecimal.as_deref(),
    );
    push_form(&mut lines, strings.binary_label, forms.binary.as_deref());
    push_form(
        &mut lines,
        strings.prime_factors_label,
        forms.prime_factors.as_deref(),
    );
    if lines.is_empty() {
        push_form(&mut lines, strings.exact_label, Some(&calculation.exact));
    }
    let (surface, track, secondary) = (ui.theme.surface, ui.theme.track, ui.theme.secondary);
    let mut close = false;
    ui.overlay(Align::End)
        .width(300)
        .background(surface)
        .radius(16)
        .padding(10, 6)
        .gap(3)
        .show(|ui| {
            ui.text(strings.details)
                .font(Font::SmallStrong)
                .color(secondary);
            for line in &lines {
                ui.row()
                    .background(track)
                    .radius(8)
                    .padding(6, 2)
                    .show(|ui| {
                        ui.text(line).font(Font::Small);
                    });
            }
            close = ui.take(Key::Back) || ui.take(Key::OK) || ui.take(Key::EXE);
        });
    if close {
        app.modal = Modal::None;
    }
}

fn push_form(lines: &mut FixedVec<String<96>, 4>, label: &str, value: Option<&str>) {
    if let Some(value) = value {
        let mut line = String::new();
        let _ = write!(line, "{label}{value}");
        let _ = lines.push(line);
    }
}
