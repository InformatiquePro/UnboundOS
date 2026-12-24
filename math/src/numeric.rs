// SPDX-License-Identifier: GPL-3.0-only

use crate::abi::{MathErr, RealOperation};

/// Shared finite real arithmetic for domain applications that need the same
/// numerical rules as Calculation without embedding another evaluator.
pub fn real_operation(
    operation: RealOperation,
    left: f64,
    right: f64,
) -> Result<f64, MathErr> {
    if !left.is_finite() || !right.is_finite() {
        return Err(MathErr::Overflow);
    }
    let value = match operation {
        RealOperation::Add => left + right,
        RealOperation::Subtract => left - right,
        RealOperation::Multiply => left * right,
        RealOperation::Divide => {
            if right == 0.0 {
                return Err(MathErr::DomainError);
            }
            left / right
        }
        RealOperation::IntegerPower => {
            if libm::trunc(right) != right || !(-127.0..=127.0).contains(&right) {
                return Err(MathErr::DomainError);
            }
            let exponent = right as i8;
            if left == 0.0 && exponent < 0 {
                return Err(MathErr::DomainError);
            }
            integer_power(left, exponent)
        }
    };
    if value.is_finite() {
        Ok(value)
    } else {
        Err(MathErr::Overflow)
    }
}

fn integer_power(mut base: f64, exponent: i8) -> f64 {
    if exponent == 0 {
        return 1.0;
    }
    let mut result = 1.0;
    let mut remaining = exponent.unsigned_abs();
    while remaining > 0 {
        if remaining & 1 == 1 {
            result *= base;
        }
        base *= base;
        remaining >>= 1;
    }
    if exponent < 0 {
        1.0 / result
    } else {
        result
    }
}
