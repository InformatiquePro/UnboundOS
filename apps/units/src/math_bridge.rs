// SPDX-License-Identifier: GPL-3.0-only

use crate::error::EvalError;
use librecalc_math::RealOperation;

fn operation(code: RealOperation, left: f64, right: f64) -> Result<f64, EvalError> {
    librecalc_math::real_operation(code, left, right).map_err(|error| match error {
        librecalc_math::MathErr::DomainError if code == RealOperation::Divide => {
            EvalError::DivisionByZero
        }
        librecalc_math::MathErr::DomainError if code == RealOperation::IntegerPower => {
            EvalError::InvalidExponent
        }
        _ => EvalError::NonFiniteResult,
    })
}

pub fn add(left: f64, right: f64) -> Result<f64, EvalError> {
    operation(RealOperation::Add, left, right)
}

pub fn subtract(left: f64, right: f64) -> Result<f64, EvalError> {
    operation(RealOperation::Subtract, left, right)
}

pub fn multiply(left: f64, right: f64) -> Result<f64, EvalError> {
    operation(RealOperation::Multiply, left, right)
}

pub fn divide(left: f64, right: f64) -> Result<f64, EvalError> {
    operation(RealOperation::Divide, left, right)
}

pub fn power(base: f64, exponent: i8) -> Result<f64, EvalError> {
    operation(
        RealOperation::IntegerPower,
        base,
        f64::from(exponent),
    )
}
