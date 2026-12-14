// SPDX-License-Identifier: GPL-3.0-only

use super::eval;
use alloc::string::String;

fn calculate(input: &str) -> String {
    let mut output = [0u8; 2048];
    let length = eval(input, &mut output).unwrap_or_else(|error| panic!("{input}: {error:?}"));
    core::str::from_utf8(&output[..length]).unwrap().into()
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
