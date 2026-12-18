// SPDX-License-Identifier: GPL-3.0-only

use super::eval;
use alloc::string::String;
use librecalc_math::abi::{EvalSettings, Scalar};
use librecalc_math::arena::Arena;
use librecalc_math::{parser, simplify, vm};

fn calculate(input: &str) -> String {
    let mut output = [0u8; 2048];
    let length = eval(input, &mut output).unwrap_or_else(|error| panic!("{input}: {error:?}"));
    core::str::from_utf8(&output[..length]).unwrap().into()
}

fn calculate_native(input: &str) -> Scalar {
    let mut arena = Arena::new();
    let expression = parser::parse_into(&mut arena, input)
        .unwrap_or_else(|error| panic!("native parse {input}: {error:?}"));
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
    .unwrap_or_else(|error| panic!("native evaluation {input}: {error:?}"))
}

fn rational(numerator: i64, denominator: i64) -> (i64, i64) {
    assert_ne!(denominator, 0);
    let (mut numerator, mut denominator) = if denominator < 0 {
        (-numerator, -denominator)
    } else {
        (numerator, denominator)
    };
    let mut left = numerator.unsigned_abs();
    let mut right = denominator as u64;
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    numerator /= left as i64;
    denominator /= left as i64;
    (numerator, denominator)
}

fn rational_text(value: (i64, i64)) -> String {
    if value.1 == 1 {
        alloc::format!("{}", value.0)
    } else {
        alloc::format!("{}/{}", value.0, value.1)
    }
}

#[test]
fn evaluates_every_symbolic_toolbox_command() {
    let cases = [
        ("5*5", "25"),
        ("deriv(x^3,x)", "3x^2"),
        ("deriv(x^3,x,2)", "12"),
        ("int(x^2,x,0,3)", "9"),
        ("sum(n,n,1,5)", "15"),
        ("prod(n,n,1,4)", "24"),
        ("derivn(x^4,x,3)", "24x"),
        ("tangent(x^2,x,2)", "4x - 4"),
        ("abs(3+4i)", "5"),
        ("arg(1+i)", "1/4·π"),
        ("Re(3+4i)", "3"),
        ("Im(3+4i)", "4"),
        ("conj(3+4i)", "3 - 4i"),
        ("polar(1+i)", "√2·exp(1/4·i·π)"),
        ("rect(polar(1+i))", "1 + i"),
        ("circexp(cos(x))", "1/2·exp(i·x) + 1/2·exp(-i·x)"),
        ("comb(5,2)", "10"),
        ("perm(5,2)", "20"),
        ("5!", "120"),
        ("floor(7/3)", "2"),
        ("ceil(7/3)", "3"),
        ("logb(2,8)", "3"),
        ("root(3,8)", "2"),
        ("sinh(0)", "0"),
        ("cosh(0)", "1"),
        ("tanh(0)", "0"),
        ("simplify(sin(x)^2+cos(x)^2)", "1"),
        ("expand((x+1)^3)", "x^3 + 3x^2 + 3x + 1"),
        ("factor(x^3-x,x)", "(x + 1)x(x - 1)"),
        ("solve(x^2-5x+6,x)", "(2,3)"),
        ("int(x^2,x)", "1/3·x^3"),
        ("taylor(exp(x),x,4)", "1/24·x^4 + 1/6·x^3 + 1/2·x^2 + x + 1"),
        ("solve(x+y=5,x-y=1,x,y)", "x = 3, y = 2"),
        ("rationalize(1/x+1/y)", "(x + y) / (x·y)"),
        ("numerator((x+1)/(x-1))", "x + 1"),
        ("denominator((x+1)/(x-1))", "x - 1"),
        ("roots(x^3-x,x)", "[-1,0,1]"),
        ("nroots(x^2-2,x)", "[-1.41421,1.41421]"),
        ("subst(x^2+1,x,3)", "10"),
        ("float(1/3)", "0.333333"),
        ("det([[1,2],[3,4]])", "-2"),
        ("inv([[1,2],[3,4]])", "[[-2,1],[3/2,-1/2]]"),
        ("transpose([[1,2],[3,4]])", "[[1,3],[2,4]]"),
        ("dot([[1,2],[3,4]],[[5,6],[7,8]])", "[[19,22],[43,50]]"),
        ("cross([1,0,0],[0,1,0])", "[0,0,1]"),
        ("trace([[1,2],[3,4]])", "5"),
        ("adj([[1,2],[3,4]])", "[[4,-2],[-3,1]]"),
        ("dim([[1,2,3],[4,5,6]],1)", "2"),
        ("dim([[1,2,3],[4,5,6]],2)", "3"),
        ("eigenvec([[2,0],[0,3]])", "[[1,0],[0,1]]"),
        ("hadamard([[1,2],[3,4]],[[5,6],[7,8]])", "[[5,12],[21,32]]"),
        ("outer([1,2],[3,4])", "[[3,4],[6,8]]"),
        ("minor([[1,2],[3,4]],1,1)", "4"),
        ("minormatrix([[1,2],[3,4]],1,1)", "4"),
        ("unit(3)", "[[1,0,0],[0,1,0],[0,0,1]]"),
        ("zero(2,3)", "[[0,0,0],[0,0,0]]"),
    ];
    for (expression, expected) in cases {
        assert_eq!(calculate(expression), expected, "{expression}");
    }
}

#[test]
fn keeps_ans_and_variables_exact_across_calculations() {
    super::assign("Ans", "7/8").unwrap();
    assert_eq!(calculate("Ans*20"), "35/2");

    super::assign("A", "5/3").unwrap();
    assert_eq!(calculate("A+1/3"), "2");
}

#[test]
fn cross_checks_thousands_of_rationals_with_native_engine_and_oracle() {
    let mut checked = 0usize;
    for left_numerator in -6i64..=6 {
        for left_denominator in 1i64..=5 {
            for right_numerator in -6i64..=6 {
                for right_denominator in 1i64..=5 {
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
                        assert_eq!(calculate(&source), rational_text(expected), "CAS: {source}");
                        assert_eq!(
                            calculate_native(&source),
                            Scalar::Rational(expected.0, expected.1),
                            "native: {source}"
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
                        assert_eq!(calculate(&source), rational_text(expected), "CAS: {source}");
                        assert_eq!(
                            calculate_native(&source),
                            Scalar::Rational(expected.0, expected.1),
                            "native: {source}"
                        );
                        checked += 1;
                    }
                }
            }
        }
    }
    assert_eq!(checked, 16_575);
}
