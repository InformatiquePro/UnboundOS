// SPDX-License-Identifier: GPL-3.0-only

//! Direct host tests for the evaluator used before Calcul falls back to Eigenmath.

use crate::abi::{EvalSettings, MathErr, Scalar};
use crate::arena::Arena;
use crate::{parser, simplify, vm};

fn evaluate(source: &str) -> Result<Scalar, MathErr> {
    evaluate_with_state(
        source,
        &[Scalar::Rational(0, 1); 26],
        Scalar::Rational(0, 1),
        true,
    )
}

fn evaluate_with_state(
    source: &str,
    vars: &[Scalar; 26],
    ans: Scalar,
    exact: bool,
) -> Result<Scalar, MathErr> {
    let mut arena = Arena::new();
    let expression = parser::parse_into(&mut arena, source)?;
    let expression = simplify::simplify_node(&mut arena, expression).unwrap_or(expression);
    vm::eval_ast(
        &arena,
        expression,
        vars,
        ans,
        None,
        &EvalSettings::default(),
        exact,
    )
}

fn rational(numerator: i64, denominator: i64) -> Scalar {
    assert_ne!(denominator, 0);
    let (numerator, denominator) = if denominator < 0 {
        (-numerator, -denominator)
    } else {
        (numerator, denominator)
    };
    let divisor = simplify::gcd_u64(numerator.unsigned_abs(), denominator as u64) as i64;
    Scalar::Rational(numerator / divisor, denominator / divisor)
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

#[test]
fn exact_and_approximate_passes_observe_the_same_ans_and_variables() {
    let vars = [Scalar::Rational(0, 1); 26];
    let ans = Scalar::Rational(7, 8);
    assert_eq!(
        evaluate_with_state("Ans*20", &vars, ans, true),
        Ok(Scalar::Rational(35, 2))
    );
    assert_eq!(
        evaluate_with_state("Ans*20", &vars, ans, false),
        Ok(Scalar::Real(17.5))
    );

    let mut vars = vars;
    vars[0] = Scalar::Rational(5, 3);
    assert_eq!(
        evaluate_with_state("A+1/3", &vars, ans, true),
        Ok(Scalar::Rational(2, 1))
    );
    assert_eq!(
        evaluate_with_state("A+1/3", &vars, ans, false),
        Ok(Scalar::Real(2.0))
    );
}

#[test]
fn exhaustively_checks_rational_arithmetic_against_an_independent_oracle() {
    let vars = [Scalar::Rational(0, 1); 26];
    let ans = Scalar::Rational(0, 1);
    let mut checked = 0usize;

    for left_numerator in -12i64..=12 {
        for left_denominator in 1i64..=9 {
            for right_numerator in -12i64..=12 {
                for right_denominator in 1i64..=9 {
                    let cases = [
                        (
                            '+',
                            rational(
                                left_numerator * right_denominator
                                    + right_numerator * left_denominator,
                                left_denominator * right_denominator,
                            ),
                        ),
                        (
                            '-',
                            rational(
                                left_numerator * right_denominator
                                    - right_numerator * left_denominator,
                                left_denominator * right_denominator,
                            ),
                        ),
                        (
                            '*',
                            rational(
                                left_numerator * right_numerator,
                                left_denominator * right_denominator,
                            ),
                        ),
                    ];
                    for (operator, expected) in cases {
                        let source = alloc::format!(
                            "({left_numerator}/{left_denominator}){operator}({right_numerator}/{right_denominator})"
                        );
                        assert_eq!(
                            evaluate_with_state(&source, &vars, ans, true),
                            Ok(expected),
                            "exact: {source}"
                        );
                        let approximate = evaluate_with_state(&source, &vars, ans, false)
                            .unwrap_or_else(|error| panic!("approximate: {source}: {error:?}"));
                        let tolerance = 1e-12 * expected.as_f64().abs().max(1.0);
                        assert!(
                            (approximate.as_f64() - expected.as_f64()).abs() <= tolerance,
                            "approximate: {source}: {approximate:?} != {expected:?}"
                        );
                        checked += 1;
                    }

                    if right_numerator != 0 {
                        let source = alloc::format!(
                            "({left_numerator}/{left_denominator})/({right_numerator}/{right_denominator})"
                        );
                        let expected = rational(
                            left_numerator * right_denominator,
                            left_denominator * right_numerator,
                        );
                        assert_eq!(
                            evaluate_with_state(&source, &vars, ans, true),
                            Ok(expected),
                            "exact: {source}"
                        );
                        let approximate = evaluate_with_state(&source, &vars, ans, false)
                            .unwrap_or_else(|error| panic!("approximate: {source}: {error:?}"));
                        let tolerance = 1e-12 * expected.as_f64().abs().max(1.0);
                        assert!(
                            (approximate.as_f64() - expected.as_f64()).abs() <= tolerance,
                            "approximate: {source}: {approximate:?} != {expected:?}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }

    assert_eq!(checked, 200_475);
}
