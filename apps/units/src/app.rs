use alloc::{format, string::String};

use librecalc_abi::setting;

use crate::{
    editor::ExpressionEditor,
    engine::evaluate,
    error::EvalError,
    normalize::normalize_input,
    presets::FormulaPreset,
    request::{expression_without_target, has_conversion_marker},
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolboxTab {
    Formulas,
    ConvertTo,
    Units,
}

#[derive(Clone, Copy)]
pub enum Modal {
    None,
    Toolbox { tab: ToolboxTab },
}

pub struct AppState {
    pub editor: ExpressionEditor,
    pub target_unit: Option<String>,
    pub result: Option<Result<crate::conversion::EvalOutput, EvalError>>,
    pub modal: Modal,
}

impl AppState {
    pub fn new(en: bool) -> Self {
        let _ = en;
        Self {
            editor: ExpressionEditor::new(),
            result: None,
            target_unit: None,
            modal: Modal::None,
        }
    }

    pub fn full_expression(&self) -> String {
        if has_conversion_marker(&normalize_input(self.editor.text())) {
            return String::from(self.editor.text());
        }
        self.target_unit.as_ref().map_or_else(
            || String::from(self.editor.text()),
            |target| format!("{} -> {target}", self.editor.text()),
        )
    }

    pub fn recompute(&mut self, en: bool) {
        self.result = if self.editor.text().trim().is_empty() {
            None
        } else {
            Some(evaluate(&self.full_expression(), en))
        };
    }

    fn input_changed(&mut self, en: bool) {
        if has_conversion_marker(&normalize_input(self.editor.text())) {
            self.target_unit = None;
        }
        self.recompute(en);
    }

    pub fn set_target(&mut self, target: &str, en: bool) {
        let normalized = normalize_input(self.editor.text());
        self.editor.replace(&expression_without_target(&normalized));
        self.target_unit = Some(String::from(target));
        self.recompute(en);
    }

    pub fn clear_target(&mut self, en: bool) {
        self.target_unit = None;
        self.recompute(en);
    }

    pub fn clear(&mut self, en: bool) {
        self.editor.clear();
        self.target_unit = None;
        self.recompute(en);
    }

    pub fn load_preset(&mut self, preset: &FormulaPreset, en: bool) {
        self.editor.replace(preset.expression);
        self.target_unit = preset.target.map(String::from);
        self.recompute(en);
    }

    pub fn append_unit(&mut self, unit: &str, en: bool) {
        if self.editor.insert_unit(unit) {
            self.input_changed(en);
        }
    }

    pub fn insert(&mut self, value: &str, en: bool) {
        if self.editor.insert(value) {
            self.input_changed(en);
        }
    }

    pub fn backspace(&mut self, en: bool) {
        if self.editor.backspace() {
            self.input_changed(en);
        }
    }
}

pub fn main() -> u32 {
    let en = librecalc_abi::setting(setting::LANGUAGE) == Ok(1);
    let mut state = AppState::new(en);
    graphite_ui::run(|ui| crate::view::render_app(ui, &mut state))
}
