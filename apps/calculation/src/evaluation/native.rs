// SPDX-License-Identifier: GPL-3.0-only

//! Exact and approximate evaluation performed by LibreCalc's small native engine.

use alloc::string::String;

use librecalc_math::{self as math, EvalSettings, MathErr, Scalar};

use super::{error_label, Evaluator};
use crate::history::Calculation;

impl Evaluator {
    pub(super) fn evaluate_native(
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
                if !is_valid(scalar) {
                    calculation.is_error = true;
                    calculation
                        .exact
                        .push_str(error_label(MathErr::DomainError));
                    return false;
                }
                calculation.scalar = scalar;
                format_scalar(scalar, &self.settings, true, &mut calculation.exact);
                if let Ok(decimal) = math::eval_approx(&self.context, simplified, &self.settings) {
                    format_scalar(decimal, &self.settings, false, &mut calculation.decimal);
                }
                // Exact and approximate forms must observe the same state. In particular,
                // updating Ans before eval_approx would make `Ans*20` use the new answer on
                // its second pass (7/8, then Ans*20 used to display 35/2 ≈ 350).
                math::set_ans(&mut self.context, scalar);
                if let Some(variable) = assigned_variable {
                    let _ = math::set_var(&mut self.context, variable, scalar);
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
}

fn is_valid(scalar: Scalar) -> bool {
    match scalar {
        Scalar::Undefined | Scalar::Rational(_, 0) => false,
        Scalar::Real(value) => value.is_finite(),
        Scalar::Complex(real, imaginary) => real.is_finite() && imaginary.is_finite(),
        Scalar::Rational(_, _) => true,
    }
}

fn format_scalar(scalar: Scalar, settings: &EvalSettings, exact: bool, output: &mut String) {
    let mut buffer = [0u8; 64];
    let length = math::format_scalar(&scalar, settings, exact, &mut buffer);
    output.push_str(core::str::from_utf8(&buffer[..length]).unwrap_or("?"));
}
