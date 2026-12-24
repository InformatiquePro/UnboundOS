use alloc::string::String;

use crate::{
    analysis::analyze_equation, editor::EquationEditor, error::AnalysisError, model::AnalysisResult,
};

pub enum Modal {
    None,
    Toolbox,
    Elements {
        query: String,
    },
    AtomConfig {
        symbol: &'static str,
        count: u8,
        charge: i8,
    },
}

pub struct AppState {
    pub editor: EquationEditor,
    pub result: Option<Result<AnalysisResult, AnalysisError>>,
    pub modal: Modal,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            editor: EquationEditor::new(""),
            result: None,
            modal: Modal::None,
        }
    }

    pub fn analyze(&mut self) {
        self.result = if self.editor.text().trim().is_empty() {
            None
        } else {
            Some(analyze_equation(self.editor.text()))
        };
    }

    pub fn input_changed(&mut self) {
        self.result = None;
    }

    pub fn replace_equation(&mut self, equation: &str) {
        self.editor.replace(equation);
        self.analyze();
    }

    pub fn clear(&mut self) {
        self.editor.clear();
        self.result = None;
    }
}

pub fn main() -> u32 {
    let mut state = AppState::new();
    graphite_ui::run(|ui| crate::view::render_app(ui, &mut state))
}
