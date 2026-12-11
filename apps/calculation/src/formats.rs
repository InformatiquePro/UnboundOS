// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use core::fmt::Write;

use librecalc_math::Scalar;

use crate::history::Calculation;

const MAX_FACTORED_INTEGER: u64 = 1_000_000_000_000;

pub struct AlternativeForms {
    pub decimal: Option<String>,
    pub hexadecimal: Option<String>,
    pub binary: Option<String>,
    pub prime_factors: Option<String>,
}

impl AlternativeForms {
    pub fn for_calculation(calculation: &Calculation) -> Self {
        let integer = match calculation.scalar {
            Scalar::Rational(value, 1) => Some(value),
            _ => None,
        };
        Self {
            decimal: (!calculation.decimal.is_empty()).then(|| calculation.decimal.clone()),
            hexadecimal: integer.map(|value| format_radix(value, 16)),
            binary: integer.map(|value| format_radix(value, 2)),
            prime_factors: integer.and_then(factor_integer),
        }
    }
}

fn format_radix(value: i64, radix: u8) -> String {
    let mut output = String::new();
    if value < 0 {
        output.push('−');
    }
    match radix {
        16 => {
            let _ = write!(output, "0x{:X}", value.unsigned_abs());
        }
        2 => {
            let _ = write!(output, "0b{:b}", value.unsigned_abs());
        }
        _ => unreachable!(),
    }
    output
}

fn factor_integer(value: i64) -> Option<String> {
    let mut remaining = value.unsigned_abs();
    if !(2..MAX_FACTORED_INTEGER).contains(&remaining) {
        return None;
    }
    let mut output = String::new();
    if value < 0 {
        output.push_str("−1");
    }
    let mut prime = 2;
    while prime * prime <= remaining {
        let mut exponent = 0;
        while remaining.is_multiple_of(prime) {
            remaining /= prime;
            exponent += 1;
        }
        if exponent > 0 {
            push_factor(&mut output, prime, exponent);
        }
        prime += if prime == 2 { 1 } else { 2 };
    }
    if remaining > 1 {
        push_factor(&mut output, remaining, 1);
    }
    Some(output)
}

fn push_factor(output: &mut String, prime: u64, exponent: u32) {
    if !output.is_empty() {
        output.push('·');
    }
    let _ = write!(output, "{prime}");
    if exponent > 1 {
        let _ = write!(output, "^{exponent}");
    }
}
