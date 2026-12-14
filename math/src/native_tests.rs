// SPDX-License-Identifier: GPL-3.0-only

//! Direct host tests for the evaluator used before Calcul falls back to Eigenmath.

use crate::abi::{EvalSettings, MathErr, Scalar};
use crate::arena::Arena;
use crate::{parser, simplify, vm};

fn evaluate(source: &str) -> Result<Scalar, MathErr> {
    let mut arena = Arena::new();
    let expression = parser::parse_into(&mut arena, source)?;
    let expression = simplify::simplify_node(&mut arena, expression).unwrap_or(expression);
    vm::eval_ast(
        &arena,
        expression,
        &[Scalar::Rational(0, 1); 26],
        Scalar::Rational(0, 1),
        None,
        &EvalSettings::default(),
        true,
    )
}

#[test]
fn evaluates_native_toolbox_arithmetic_exactly() {
    let cases = [
        ("5*5", 25.0),
        ("gcd(84,30)", 6.0),
        ("lcm(12,18)", 36.0),
        ("comb(10,3)", 120.0),
        ("perm(6,2)", 30.0),
        ("7!", 5040.0),
        ("floor(7/3)", 2.0),
        ("ceil(7/3)", 3.0),
        ("abs(-42)", 42.0),
    ];
    for (source, expected) in cases {
        let actual = evaluate(source).unwrap_or_else(|error| panic!("{source}: {error:?}"));
        assert!(
            (actual.as_f64() - expected).abs() < 1e-12,
            "{source}: {actual:?}"
        );
    }
    assert_eq!(evaluate("5*5"), Ok(Scalar::Rational(25, 1)));
}

#[test]
fn exposes_invalid_values_for_the_application_to_reject() {
    let division_by_zero = evaluate("1/0").unwrap();
    assert!(
        matches!(division_by_zero, Scalar::Undefined)
            || matches!(division_by_zero, Scalar::Real(value) if !value.is_finite())
    );
    assert!(matches!(evaluate("gcd(1)"), Ok(Scalar::Real(value)) if value.is_nan()));
    assert_eq!(evaluate("2+"), Err(MathErr::Syntax));
}
