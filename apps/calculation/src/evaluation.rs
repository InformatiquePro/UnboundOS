// SPDX-License-Identifier: GPL-3.0-only

use alloc::boxed::Box;
use alloc::string::{String, ToString};

use librecalc_abi::setting;
use librecalc_math::{
    self as math, AngleMode, ComplexFormat, EvalSettings, MathContext, MathErr, Scalar,
};

use crate::history::Calculation;
use crate::strings;

mod cas;
mod native;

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
        let cas_only = cas::requires_cas(source);
        let native_ok =
            !cas_only && self.evaluate_native(source, assigned_variable, &mut calculation);
        self.evaluate_cas(source, cas_only, native_ok, &mut calculation);
        self.synchronize_variables(assigned_variable, &calculation);
        math::reset_arena(&mut self.context);
        calculation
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

pub(super) fn error_label(error: MathErr) -> &'static str {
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
