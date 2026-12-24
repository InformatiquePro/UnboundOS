// SPDX-License-Identifier: GPL-3.0-only

//! Direct host tests for the evaluator used before Calcul falls back to Eigenmath.

use crate::abi::{EvalSettings, MathErr, Scalar};
use crate::arena::Arena;
use crate::{linalg, parser, simplify, solvers, stats_prob, vm};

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

fn assert_invalid_numeric(source: &str) {
    assert!(
        matches!(evaluate(source), Err(MathErr::DomainError))
            || matches!(evaluate(source), Ok(Scalar::Real(value)) if value.is_nan()),
        "{source}: {:?}",
        evaluate(source)
    );
}

#[test]
fn rejects_incomplete_or_overflowing_numeric_literals() {
    for source in [".", "1e+", "1e-", "1..2"] {
        assert_eq!(evaluate(source), Err(MathErr::Syntax), "{source}");
    }

    assert_eq!(
        evaluate("9223372036.854775808"),
        Ok(Scalar::Real(9_223_372_036.854_776))
    );
}

#[test]
fn rejects_invalid_discrete_function_arguments() {
    for source in [
        "0.5!",
        "gcd(4.5,3)",
        "lcm(4,2.5)",
        "comb(-1,0)",
        "comb(5,1.5)",
        "perm(-1,0)",
        "perm(5,1.5)",
    ] {
        assert_invalid_numeric(source);
    }
}

#[test]
fn reports_integer_overflow_instead_of_returning_wrapped_results() {
    for source in [
        "lcm(9223372036854775807,9223372036854775806)",
        "comb(68,34)",
        "perm(21,21)",
    ] {
        assert_invalid_numeric(source);
    }
}

#[test]
fn elementary_functions_keep_their_mathematical_domains() {
    assert_eq!(evaluate("frac(-1.25)"), Ok(Scalar::Real(-0.25)));
    assert_eq!(evaluate("root(3,-8)"), Ok(Scalar::Real(-2.0)));
    for source in ["root(0,8)", "logb(1,10)", "logb(-2,8)", "logb(2,-8)"] {
        assert_invalid_numeric(source);
    }
}

#[test]
fn polynomial_solver_is_scale_invariant_and_numerically_stable() {
    let mut roots = [Scalar::Undefined; 3];
    assert_eq!(solvers::solve_polynomial(&[1e-20, -1e-20], &mut roots), 1);
    assert!((roots[0].as_f64() - 1.0).abs() < 1e-12);

    assert_eq!(solvers::solve_polynomial(&[1.0, 1e16, 1.0], &mut roots), 2);
    let product = roots[0].as_f64() * roots[1].as_f64();
    assert!((product - 1.0).abs() < 1e-12, "{roots:?}");

    assert_eq!(solvers::solve_polynomial(&[f64::NAN, 1.0], &mut roots), 0);
    assert_eq!(
        solvers::solve_polynomial(&[1.0, f64::INFINITY, 1.0], &mut roots),
        0
    );
}

#[test]
fn linear_solver_handles_scaled_systems_and_rejects_non_finite_data() {
    let mut solution = [0.0; 8];
    let matrix = [1e-20, 0.0, 2e-20, 0.0, 1e-20, 3e-20];
    assert_eq!(
        solvers::solve_linear_system(2, 3, &matrix, &mut solution),
        Ok(2)
    );
    assert!((solution[0] - 2.0).abs() < 1e-12);
    assert!((solution[1] - 3.0).abs() < 1e-12);

    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            solvers::solve_linear_system(1, 2, &[1.0, bad], &mut solution),
            Err(MathErr::DomainError)
        );
    }
}

#[test]
fn matrix_operations_validate_all_dimensions_and_scales() {
    let mut output = [0.0; 64];
    assert_eq!(
        linalg::mat_mul((1, 0), &[], (0, 1), &[], &mut output),
        Err(MathErr::DimensionMismatch)
    );
    assert_eq!(
        linalg::mat_mul((1, 9), &[0.0; 9], (9, 1), &[0.0; 9], &mut output),
        Err(MathErr::DimensionMismatch)
    );

    let tiny = [1e-20, 0.0, 0.0, 2e-20];
    let determinant = linalg::mat_det(2, &tiny).unwrap();
    assert!((determinant - 2e-40).abs() < 1e-52);
    linalg::mat_inv(2, &tiny, &mut output).unwrap();
    assert!((output[0] - 1e20).abs() / 1e20 < 1e-12);
    assert!((output[3] - 5e19).abs() / 5e19 < 1e-12);
    linalg::mat_rref(2, 2, &tiny, &mut output).unwrap();
    assert_eq!(&output[..4], &[1.0, 0.0, 0.0, 1.0]);

    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(linalg::mat_det(1, &[bad]), Err(MathErr::DomainError));
        assert_eq!(
            linalg::mat_inv(1, &[bad], &mut output),
            Err(MathErr::DomainError)
        );
        assert_eq!(
            linalg::mat_rref(1, 1, &[bad], &mut output),
            Err(MathErr::DomainError)
        );
    }
}

#[test]
fn statistics_are_stable_and_ignore_invalid_observations() {
    let stats = stats_prob::compute_stats_1d(&[1e12, 1e12 + 1.0, 1e12 + 2.0], &[]);
    assert!((stats.mean - (1e12 + 1.0)).abs() < 1e-9);
    assert!((stats.std_dev - (2.0f64 / 3.0).sqrt()).abs() < 1e-12);

    let filtered = stats_prob::compute_stats_1d(
        &[1.0, f64::NAN, 3.0, 4.0],
        &[2.0, 1.0, f64::NAN, f64::INFINITY],
    );
    assert_eq!(filtered.count, 2.0);
    assert_eq!(filtered.mean, 1.0);
    assert_eq!(filtered.min, 1.0);
    assert_eq!(filtered.max, 1.0);
}

#[test]
fn regressions_are_stable_and_reject_non_finite_samples() {
    let result = stats_prob::compute_regression(
        &[1e12, 1e12 + 1.0, 1e12 + 2.0],
        &[1.0, 3.0, 5.0],
        crate::abi::RegKind::Linear,
    )
    .unwrap();
    assert!((result.coeffs[0] - 2.0).abs() < 1e-12);
    assert!((result.r2 - 1.0).abs() < 1e-12);

    assert!(matches!(
        stats_prob::compute_regression(&[1.0, f64::NAN], &[1.0, 2.0], crate::abi::RegKind::Linear,),
        Err(MathErr::DomainError)
    ));
}

#[test]
fn probability_functions_reject_invalid_parameters_and_bound_large_cdfs() {
    assert!(stats_prob::normal_pdf(0.0, 0.0, f64::INFINITY).is_nan());
    assert!(stats_prob::normal_cdf(0.0, 0.0, f64::NAN).is_nan());
    assert_eq!(stats_prob::normal_pdf(f64::INFINITY, 0.0, 1.0), 0.0);
    assert_eq!(stats_prob::normal_cdf(f64::NEG_INFINITY, 0.0, 1.0), 0.0);
    assert_eq!(stats_prob::normal_cdf(f64::INFINITY, 0.0, 1.0), 1.0);
    assert!(stats_prob::normal_inv(0.5, 0.0, f64::INFINITY).is_nan());
    assert!(stats_prob::binomial_pmf(0, 1, f64::NAN).is_nan());
    assert!(stats_prob::binomial_cdf(0, 1, f64::NAN).is_nan());
    assert!(stats_prob::poisson_pmf(0, -1.0).is_nan());
    assert!(stats_prob::poisson_cdf(3, -1.0).is_nan());
    assert_eq!(stats_prob::binomial_cdf(u32::MAX, u32::MAX, 0.5), 1.0);
    assert_eq!(stats_prob::poisson_cdf(u32::MAX, 1.0), 1.0);
}

#[test]
fn exact_arithmetic_handles_the_minimum_integer_without_panicking() {
    let mut vars = [Scalar::Rational(0, 1); 26];
    vars[0] = Scalar::Rational(i64::MIN, 1);
    let negated = evaluate_with_state("0-A", &vars, Scalar::Rational(0, 1), true).unwrap();
    assert_eq!(negated, Scalar::Real(9_223_372_036_854_776_000.0));

    let reciprocal = evaluate_with_state("1/A", &vars, Scalar::Rational(0, 1), true).unwrap();
    assert!((reciprocal.as_f64() + 1.0 / 9_223_372_036_854_776_000.0).abs() < 1e-30);
}

#[test]
fn sums_and_products_reject_non_finite_or_unbounded_ranges() {
    for source in [
        "sum(n,n,0,1e309)",
        "prod(n,n,-1e309,0)",
        "sum(n,n,-1e308,1e308)",
    ] {
        assert_eq!(evaluate(source), Err(MathErr::DomainError), "{source}");
    }
}

#[test]
fn exact_positive_nullspace_solves_and_normalizes_chemical_matrices() {
    let mut output = [0i64; 8];

    // H2 + O2 -> H2O
    assert_eq!(
        crate::exact::solve_positive_integer_nullspace(2, 3, &[2, 0, -2, 0, 2, -1], &mut output,),
        3
    );
    assert_eq!(&output[..3], &[2, 1, 2]);

    // Al + HCl -> AlCl3 + H2
    assert_eq!(
        crate::exact::solve_positive_integer_nullspace(
            3,
            4,
            &[1, 0, -1, 0, 0, 1, 0, -2, 0, 1, -3, 0],
            &mut output,
        ),
        4
    );
    assert_eq!(&output[..4], &[2, 6, 2, 3]);
}

#[test]
fn exact_positive_nullspace_rejects_bad_shapes_and_non_positive_solutions() {
    let mut output = [91i64; 4];
    for (rows, cols, matrix) in [
        (0, 2, &[][..]),
        (1, 1, &[0][..]),
        (1, 3, &[1, -1][..]),
        (1, 2, &[1, 1][..]),
    ] {
        assert_eq!(
            crate::exact::solve_positive_integer_nullspace(rows, cols, matrix, &mut output),
            0
        );
    }
    assert_eq!(output, [91; 4]);
}

#[test]
fn exact_positive_nullspace_handles_large_coefficients_without_wrapping() {
    let mut output = [0i64; 2];
    assert_eq!(
        crate::exact::solve_positive_integer_nullspace(
            1,
            2,
            &[i64::MAX, -(i64::MAX - 1)],
            &mut output,
        ),
        2
    );
    assert_eq!(output, [i64::MAX - 1, i64::MAX]);
}

#[test]
fn shared_real_operations_reject_invalid_and_non_finite_results() {
    use crate::abi::RealOperation;
    use crate::numeric::real_operation;

    assert_eq!(real_operation(RealOperation::Add, 1.5, 2.0), Ok(3.5));
    assert_eq!(real_operation(RealOperation::Subtract, 1.5, 2.0), Ok(-0.5));
    assert_eq!(real_operation(RealOperation::Multiply, 1.5, 2.0), Ok(3.0));
    assert_eq!(real_operation(RealOperation::Divide, 3.0, 2.0), Ok(1.5));
    assert_eq!(real_operation(RealOperation::IntegerPower, 2.0, -3.0), Ok(0.125));
    assert_eq!(
        real_operation(RealOperation::Divide, 1.0, 0.0),
        Err(MathErr::DomainError)
    );
    assert_eq!(
        real_operation(RealOperation::IntegerPower, 0.0, -1.0),
        Err(MathErr::DomainError)
    );
    assert_eq!(
        real_operation(RealOperation::Multiply, f64::MAX, 2.0),
        Err(MathErr::Overflow)
    );
}

#[test]
fn math_table_extensions_are_append_only() {
    use core::mem::{offset_of, size_of};

    let pointer_size = size_of::<usize>();
    assert_eq!(
        offset_of!(crate::abi::MathTable, solve_positive_integer_nullspace),
        offset_of!(crate::abi::MathTable, eval_cas_raw) + pointer_size
    );
    assert_eq!(
        offset_of!(crate::abi::MathTable, real_operation),
        offset_of!(crate::abi::MathTable, solve_positive_integer_nullspace) + pointer_size
    );
    assert_eq!(
        size_of::<crate::abi::MathTable>(),
        offset_of!(crate::abi::MathTable, real_operation) + pointer_size
    );
}
