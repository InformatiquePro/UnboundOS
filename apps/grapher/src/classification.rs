// SPDX-License-Identifier: GPL-3.0-only

use librecalc_math::{AngleMode, CompiledFn, MathContext};

use crate::{formula::exponent_flags, model::FunctionKind, numbers::abs};

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    abs(a - b) <= tolerance
}

pub(crate) fn classify(ctx: &MathContext, func: &CompiledFn, text: &str) -> FunctionKind {
    let run = |x: f64| librecalc_math::run_f64(ctx, func, x, 0.0, 0.0, AngleMode::Rad);
    let (has_high_power, has_negative_power) = exponent_flags(text);

    if ["sin(", "cos(", "tan(", "sinh(", "cosh(", "tanh("]
        .iter()
        .any(|token| text.contains(token))
    {
        return FunctionKind::Trig;
    }
    if text.contains("exp(") || text.contains("e^") || text.contains("^x") {
        return FunctionKind::Exponential;
    }
    if text.contains("ln(") || text.contains("log(") || text.contains("logb(") {
        return FunctionKind::Logarithm;
    }
    if text.contains("sqrt(")
        || text.contains('√')
        || text.contains("^0.5")
        || text.contains("^(1/2)")
    {
        return FunctionKind::Sqrt;
    }
    if text.contains("abs(") || text.contains('|') {
        return FunctionKind::Abs;
    }

    let products = [run(1.0), run(2.0) * 2.0, run(3.0) * 3.0];
    if products.iter().all(|value| value.is_finite()) {
        let scale = products.iter().fold(
            0.0,
            |max, &value| if abs(value) > max { abs(value) } else { max },
        );
        let tolerance = 1e-6 * (1.0 + scale);
        if products
            .iter()
            .all(|&value| close(value, products[0], tolerance))
            && !close(products[0], 0.0, tolerance)
        {
            return FunctionKind::Inverse;
        }
    }

    let points = [-2.0, -1.0, 0.0, 1.0, 2.0, 3.0];
    let mut values = [0.0; 6];
    for (index, &x) in points.iter().enumerate() {
        let value = run(x);
        if !value.is_finite() {
            return if text.contains('/') || has_negative_power {
                FunctionKind::Rational
            } else {
                FunctionKind::Other
            };
        }
        values[index] = value;
    }
    let scale = values.iter().fold(
        0.0,
        |max, &value| if abs(value) > max { abs(value) } else { max },
    );
    let tolerance = 1e-6 * (1.0 + scale);

    if values
        .iter()
        .all(|&value| close(value, values[0], tolerance))
    {
        return FunctionKind::Constant;
    }
    let d1 = [
        values[1] - values[0],
        values[2] - values[1],
        values[3] - values[2],
        values[4] - values[3],
        values[5] - values[4],
    ];
    if d1.iter().all(|&value| close(value, d1[0], tolerance)) {
        return if close(values[2], 0.0, tolerance) {
            FunctionKind::Linear
        } else {
            FunctionKind::Affine
        };
    }
    let d2 = [d1[1] - d1[0], d1[2] - d1[1], d1[3] - d1[2], d1[4] - d1[3]];
    if d2.iter().all(|&value| close(value, d2[0], tolerance)) {
        return FunctionKind::Quadratic;
    }
    let d3 = [d2[1] - d2[0], d2[2] - d2[1], d2[3] - d2[2]];
    if d3.iter().all(|&value| close(value, d3[0], tolerance)) {
        return FunctionKind::Cubic;
    }
    let d4 = [d3[1] - d3[0], d3[2] - d3[1]];
    if close(d4[0], d4[1], tolerance) && !close(d4[0], 0.0, tolerance) {
        return FunctionKind::Polynomial;
    }
    if has_high_power {
        FunctionKind::Polynomial
    } else if text.contains('/') || has_negative_power {
        FunctionKind::Rational
    } else {
        FunctionKind::Other
    }
}
