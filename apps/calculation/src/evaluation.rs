// SPDX-License-Identifier: GPL-3.0-only

use alloc::boxed::Box;
use alloc::string::{String, ToString};

use librecalc_abi::setting;
use librecalc_math::{
    self as math, AngleMode, ComplexFormat, EvalSettings, MathContext, MathErr, Scalar,
};

use crate::history::Calculation;
use crate::strings;

pub struct Evaluator {
    pub settings: EvalSettings,
    _arena: Box<math::Arena>,
    context: MathContext,
}

impl Evaluator {
    pub fn new() -> Self {
        let mut arena = Box::new(math::Arena::new());
        let arena_ptr: *mut math::Arena = &mut *arena;
        let mut evaluator = Self {
            settings: load_system_settings(),
            _arena: arena,
            context: MathContext {
                arena_ptr,
                vars: [Scalar::Rational(0, 1); 26],
                ans: Scalar::Rational(0, 1),
                cas_hook: None,
            },
        };
        math::register_cas_backend(&mut evaluator.context, librecalc_eigenmath::eval);
        evaluator
    }

    pub fn evaluate(&mut self, expression: &str) -> Calculation {
        let (source, assigned_variable) = assignment(expression);
        let mut calculation = Calculation {
            expression: expression.to_string(),
            simplified: String::new(),
            exact: String::new(),
            decimal: String::new(),
            is_error: false,
            scalar: Scalar::Undefined,
        };
        let cas_only = ["expand(", "factor(", "solve(", "simplify(", "taylor("]
            .iter()
            .any(|command| source.starts_with(command));
        let native_ok =
            !cas_only && self.evaluate_native(source, assigned_variable, &mut calculation);
        self.evaluate_cas(source, cas_only, native_ok, &mut calculation);
        self.synchronize_variables(assigned_variable, &calculation);
        math::reset_arena(&mut self.context);
        calculation
    }

    fn evaluate_native(
        &mut self,
        source: &str,
        assigned_variable: Option<&str>,
        calculation: &mut Calculation,
    ) -> bool {
        math::reset_arena(&mut self.context);
        let ast = match math::parse(&mut self.context, source) {
            Ok(ast) => ast,
            Err(error) => {
                calculation.is_error = true;
                calculation.exact.push_str(error_label(error));
                return false;
            }
        };
        let simplified = math::simplify(&mut self.context, ast).unwrap_or(ast);
        let mut expression_buffer = [0u8; 96];
        let length = math::format_expr(&self.context, simplified, &mut expression_buffer);
        if let Ok(text) = core::str::from_utf8(&expression_buffer[..length]) {
            calculation.simplified.push_str(text);
        }
        match math::eval_exact(&self.context, simplified, &self.settings) {
            Ok(scalar) => {
                calculation.scalar = scalar;
                math::set_ans(&mut self.context, scalar);
                if let Some(variable) = assigned_variable {
                    let _ = math::set_var(&mut self.context, variable, scalar);
                }
                format_scalar(scalar, &self.settings, true, &mut calculation.exact);
                if let Ok(decimal) = math::eval_approx(&self.context, simplified, &self.settings) {
                    format_scalar(decimal, &self.settings, false, &mut calculation.decimal);
                }
                true
            }
            Err(MathErr::UndefinedSymbol) if !calculation.simplified.is_empty() => {
                calculation.exact.push_str(&calculation.simplified);
                false
            }
            Err(error) => {
                calculation.is_error = true;
                calculation.exact.push_str(error_label(error));
                false
            }
        }
    }

    fn evaluate_cas(
        &mut self,
        source: &str,
        cas_only: bool,
        native_ok: bool,
        calculation: &mut Calculation,
    ) {
        librecalc_eigenmath::set_angle_mode(self.settings.angle);
        let mut buffer = [0u8; 256];
        match math::eval_cas_raw(&mut self.context, source, &mut buffer) {
            Ok(length) => {
                let result = core::str::from_utf8(&buffer[..length]).unwrap_or("?");
                if !(native_ok && result.contains('.')) {
                    calculation.exact.clear();
                    calculation.exact.push_str(result);
                    calculation.is_error = false;
                    if librecalc_eigenmath::has_variables(result) || result.contains('[') {
                        calculation.decimal.clear();
                    }
                }
            }
            Err(error)
                if cas_only
                    || (!native_ok
                        && !calculation.is_error
                        && error != MathErr::UndefinedSymbol) =>
            {
                calculation.is_error = true;
                calculation.exact.clear();
                calculation.exact.push_str(error_label(error));
            }
            Err(_) => {}
        }
    }

    fn synchronize_variables(
        &mut self,
        assigned_variable: Option<&str>,
        calculation: &Calculation,
    ) {
        if calculation.is_error {
            return;
        }
        for name in core::iter::once("Ans").chain(assigned_variable) {
            if librecalc_eigenmath::assign(name, &calculation.exact).is_err()
                && !calculation.decimal.is_empty()
            {
                let _ = librecalc_eigenmath::assign(name, &calculation.decimal);
            }
        }
    }
}

fn assignment(expression: &str) -> (&str, Option<&str>) {
    let Some((left, right)) = expression.split_once("->") else {
        return (expression, None);
    };
    let variable = right.trim();
    if variable.len() == 1 && variable.as_bytes()[0].is_ascii_uppercase() {
        (left.trim(), Some(variable))
    } else {
        (expression, None)
    }
}

fn format_scalar(scalar: Scalar, settings: &EvalSettings, exact: bool, output: &mut String) {
    let mut buffer = [0u8; 64];
    let length = math::format_scalar(&scalar, settings, exact, &mut buffer);
    output.push_str(core::str::from_utf8(&buffer[..length]).unwrap_or("?"));
}

fn load_system_settings() -> EvalSettings {
    let angle = match librecalc_abi::setting(setting::ANGLE_UNIT).unwrap_or(0) {
        1 => AngleMode::Deg,
        2 => AngleMode::Grad,
        _ => AngleMode::Rad,
    };
    let complex = match librecalc_abi::setting(setting::COMPLEX_FORMAT).unwrap_or(0) {
        2 => ComplexFormat::Polar,
        _ => ComplexFormat::Cartesian,
    };
    let precision = librecalc_abi::setting(setting::PRECISION).unwrap_or(10);
    EvalSettings {
        angle,
        complex,
        precision: if (1..=14).contains(&precision) {
            precision as u8
        } else {
            10
        },
    }
}

fn error_label(error: MathErr) -> &'static str {
    let labels = strings::get().errors;
    match error {
        MathErr::Ok => "",
        MathErr::Syntax => labels[0],
        MathErr::UndefinedSymbol => labels[1],
        MathErr::DomainError => labels[2],
        MathErr::DimensionMismatch => labels[3],
        MathErr::SingularMatrix => labels[4],
        MathErr::OutOfMemory => labels[5],
        MathErr::Overflow => labels[6],
        MathErr::InvalidArgCount => labels[7],
    }
}
