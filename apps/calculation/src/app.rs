// SPDX-License-Identifier: GPL-3.0-only

use alloc::vec::Vec;

use crate::editor::{Editor, Kind};
use crate::evaluation::Evaluator;
use crate::history::{Calculation, HistoryPart, HistorySelection};

const MAX_EXPRESSION_LENGTH: usize = 160;
const MAX_HISTORY_LENGTH: usize = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Modal {
    None,
    ToolboxCategories,
    ToolboxItems(usize),
    Variables,
    Details(usize),
}

pub struct CalculatorApp {
    pub input: Editor,
    pub history: Vec<Calculation>,
    pub selection: Option<HistorySelection>,
    pub added: bool,
    pub modal: Modal,
    pub evaluator: Evaluator,
}

impl CalculatorApp {
    pub fn new() -> Self {
        Self {
            input: Editor::default(),
            history: Vec::new(),
            selection: None,
            added: false,
            modal: Modal::None,
            evaluator: Evaluator::new(),
        }
    }

    pub fn insert(&mut self, text: &str) {
        self.selection = None;
        if self.input.text().len() + text.len() <= MAX_EXPRESSION_LENGTH {
            self.input.type_str(text);
        }
    }

    /// Inserts calculator-style scientific notation and leaves the caret in the exponent.
    pub fn insert_scientific_notation(&mut self) {
        self.selection = None;
        if self.input.text().len() + 6 > MAX_EXPRESSION_LENGTH {
            return;
        }
        let follows_operator = self
            .input
            .before()
            .is_some_and(|character| "+-*/=,;:".contains(character));
        if !self.input.is_empty() && !follows_operator {
            self.input.type_char('*');
        }
        self.input.type_str("10");
        self.input.node(Kind::Power, 0);
    }

    pub fn evaluate_input(&mut self) {
        let text = self.input.text();
        let expression = text.trim();
        if expression.is_empty() {
            return;
        }
        if self.history.len() >= MAX_HISTORY_LENGTH {
            self.history.remove(0);
        }
        self.added = !self.added;
        self.history.push(self.evaluator.evaluate(expression));
        self.input = Editor::default();
        self.selection = None;
    }

    pub fn confirm_selection(&mut self) {
        let Some(selection) = self.selection else {
            self.evaluate_input();
            return;
        };
        if selection.part == HistoryPart::More {
            self.modal = Modal::Details(selection.row);
            return;
        }
        let Some(calculation) = self.history.get(selection.row) else {
            self.selection = None;
            return;
        };
        let text = match selection.part {
            HistoryPart::Expression => &calculation.expression,
            HistoryPart::Result => &calculation.exact,
            HistoryPart::More => unreachable!(),
        };
        self.input = Editor::from(text);
        self.selection = None;
    }

    pub fn select_older(&mut self) {
        if self.history.is_empty() {
            return;
        }
        self.selection = Some(match self.selection {
            None => HistorySelection::expression(self.history.len() - 1),
            Some(mut selection) => {
                selection.row = selection.row.saturating_sub(1);
                selection
            }
        });
    }

    pub fn select_newer(&mut self) {
        let Some(mut selection) = self.selection else {
            return;
        };
        if selection.row + 1 < self.history.len() {
            selection.row += 1;
            self.selection = Some(selection);
        } else {
            self.selection = None;
        }
    }

    pub fn select_previous_part(&mut self) -> bool {
        let Some(selection) = &mut self.selection else {
            return false;
        };
        selection.part = selection.part.previous();
        true
    }

    pub fn select_next_part(&mut self) -> bool {
        let Some(selection) = &mut self.selection else {
            return false;
        };
        selection.part = selection.part.next();
        true
    }
}
