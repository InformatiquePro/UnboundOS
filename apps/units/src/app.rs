use alloc::{format, string::String};

use librecalc_abi::setting;

use crate::{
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
    pub expression: String,
    pub target_unit: Option<String>,
    pub result: Result<crate::conversion::EvalOutput, EvalError>,
    pub modal: Modal,
}

impl AppState {
    pub fn new(en: bool) -> Self {
        let expression = String::from("48m + 8km");
        Self {
            result: evaluate(&expression, en),
            expression,
            target_unit: None,
            modal: Modal::None,
        }
    }

    pub fn full_expression(&self) -> String {
        if has_conversion_marker(&normalize_input(&self.expression)) {
            return self.expression.clone();
        }
        self.target_unit.as_ref().map_or_else(
            || self.expression.clone(),
            |target| format!("{} -> {target}", self.expression),
        )
    }

    pub fn recompute(&mut self, en: bool) {
        self.result = evaluate(&self.full_expression(), en);
    }

    pub fn set_expression(&mut self, expression: String, en: bool) {
        if has_conversion_marker(&normalize_input(&expression)) {
            self.target_unit = None;
        }
        self.expression = expression;
        self.recompute(en);
    }

    pub fn set_target(&mut self, target: &str, en: bool) {
        let normalized = normalize_input(&self.expression);
        self.expression = expression_without_target(&normalized);
        self.target_unit = Some(String::from(target));
        self.recompute(en);
    }

    pub fn clear_target(&mut self, en: bool) {
        self.target_unit = None;
        self.recompute(en);
    }

    pub fn clear(&mut self, en: bool) {
        self.expression.clear();
        self.target_unit = None;
        self.recompute(en);
    }

    pub fn load_preset(&mut self, preset: &FormulaPreset, en: bool) {
        self.expression = String::from(preset.expression);
        self.target_unit = preset.target.map(String::from);
        self.recompute(en);
    }

    pub fn append_unit(&mut self, unit: &str, en: bool) {
        match self.expression.chars().last() {
            Some(character) if character.is_ascii_alphabetic() || character == ')' => {
                self.expression.push_str(" * ");
            }
            Some(character) if character.is_ascii_digit() => self.expression.push(' '),
            _ => {}
        }
        self.expression.push_str(unit);
        self.recompute(en);
    }
}

pub fn main() -> u32 {
    let en = librecalc_abi::setting(setting::LANGUAGE) == Ok(1);
    let mut state = AppState::new(en);
    graphite_ui::run(|ui| crate::view::render_app(ui, &mut state))
}
