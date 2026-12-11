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
    pub result: Result<AnalysisResult, AnalysisError>,
    pub modal: Modal,
}

impl AppState {
    pub fn new() -> Self {
        let editor = EquationEditor::new("C3H8 + O2 -> CO2 + H2O");
        let result = analyze_equation(editor.text());
        Self {
            editor,
            result,
            modal: Modal::None,
        }
    }

    pub fn recompute(&mut self) {
        self.result = analyze_equation(self.editor.text());
    }

    pub fn replace_equation(&mut self, equation: &str) {
        self.editor.replace(equation);
        self.recompute();
    }

    pub fn clear(&mut self) {
        self.editor.clear();
        self.recompute();
    }
}

pub fn main() -> u32 {
    let mut state = AppState::new();
    graphite_ui::run(|ui| crate::view::render_app(ui, &mut state))
}
