// SPDX-License-Identifier: GPL-3.0-only

//! Routing and result handling for the Eigenmath computer algebra backend.

use librecalc_math::{self as math, MathErr};

use super::{Evaluator, error_label};
use crate::history::Calculation;

/// Commands whose symbolic meaning is richer than the native evaluator's placeholder nodes.
const SYMBOLIC_COMMANDS: &[&str] = &[
    "circexp(",
    "eigenvec(",
    "expand(",
    "expform(",
    "factor(",
    "float(",
    "logform(",
    "nroots(",
    "roots(",
    "simplify(",
    "solve(",
    "subst(",
    "taylor(",
];

pub(super) fn requires_cas(source: &str) -> bool {
    SYMBOLIC_COMMANDS
        .iter()
        .any(|command| source.starts_with(command))
}

impl Evaluator {
    pub(super) fn evaluate_cas(
        &mut self,
        source: &str,
        cas_only: bool,
        native_ok: bool,
        calculation: &mut Calculation,
    ) {
        librecalc_eigenmath::set_angle_mode(self.settings.angle);
        // Symbolic matrices and expanded polynomials regularly exceed 256 bytes.
        let mut buffer = [0u8; 512];
        match math::eval_cas_raw(&mut self.context, source, &mut buffer) {
            Ok(length) => {
                let result = core::str::from_utf8(&buffer[..length]).unwrap_or("?");
                // A decimal result from Eigenmath must not replace a more precise native value.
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

    pub(super) fn synchronize_variables(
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
