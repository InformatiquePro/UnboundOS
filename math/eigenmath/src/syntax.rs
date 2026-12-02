// SPDX-License-Identifier: GPL-3.0-only
//! Translates between Calcul's syntax and Eigenmath's.
//!
//! Calcul writes `ln`, `log` (base 10), `asin`, `√`, `π`, `e`, `sum(f, n, a, b)`... Eigenmath
//! writes `log` (natural), `arcsin`, `sqrt`, `pi`, `exp(1)`, `sum(n, a, b, f)`. Functions that
//! Eigenmath can't do (gcd, round...) are refused, so Calcul falls back to its own evaluator.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use librecalc_math::{AngleMode, MathErr};

pub struct Request {
    pub expression: String,
    /// Tried in turn while the previous attempt fails or gives no result: for solve(), the
    /// quadratic formula then `nroots` after `roots`, which only finds rational roots.
    pub fallbacks: Vec<String>,
}

pub fn to_eigenmath(input: &str, angle: AngleMode) -> Result<Request, MathErr> {
    let mut translator = Translator {
        angle,
        fallbacks: Vec::new(),
        base_10: false,
    };
    let mut expression = translator.expression(input)?;
    if translator.base_10 {
        // log(1000) / log(10) stays a sum of logarithms of primes without it.
        expression = format!("simplify({expression})");
    }
    Ok(Request {
        expression,
        fallbacks: translator.fallbacks,
    })
}

struct Translator {
    angle: AngleMode,
    fallbacks: Vec<String>,
    base_10: bool,
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_name(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Splits `(a, b, c)rest` into `["a", "b", "c"]` and `rest`.
fn split_call(text: &str) -> Result<(Vec<&str>, &str), MathErr> {
    let mut depth = 0;
    let mut args = Vec::new();
    let mut start = 1;
    for (index, c) in text.char_indices() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth -= 1;
                if depth == 0 {
                    args.push(&text[start..index]);
                    if args.len() == 1 && args[0].trim().is_empty() {
                        args.clear();
                    }
                    return Ok((args, &text[index + 1..]));
                }
            }
            ',' if depth == 1 => {
                args.push(&text[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    Err(MathErr::Syntax)
}

/// Eigenmath commands and keywords that mean something else in Calcul (or nothing).
const RESERVED: &[&str] = &[
    "binding", "break", "clear", "clock", "do", "draw", "eval", "exit", "for", "last", "loop",
    "nil", "print", "quote", "run", "status", "stop", "test", "trace", "tty",
];

impl Translator {
    fn expression(&mut self, source: &str) -> Result<String, MathErr> {
        let mut out = String::new();
        let mut rest = source;
        while let Some(c) = rest.chars().next() {
            if is_name_start(c) {
                let length = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
                let name = &rest[..length];
                rest = &rest[length..];
                if rest.starts_with('(') {
                    let (args, after) = split_call(rest)?;
                    rest = after;
                    out.push_str(&self.call(name, &args)?);
                } else {
                    out.push(' ');
                    out.push_str(self.name(name)?);
                    out.push(' ');
                }
                continue;
            }
            rest = &rest[c.len_utf8()..];
            match c {
                '√' if rest.starts_with('(') => out.push_str(" sqrt"),
                '√' => {
                    // √2, √x: the operand is the number or name that follows.
                    let length = rest.find(|c: char| !is_name(c) && c != '.').unwrap_or(rest.len());
                    if length == 0 {
                        return Err(MathErr::Syntax);
                    }
                    let operand = self.expression(&rest[..length])?;
                    rest = &rest[length..];
                    out.push_str(&format!(" sqrt({operand})"));
                }
                'π' => out.push_str(" pi "),
                '×' | '·' => out.push('*'),
                '÷' => out.push('/'),
                '−' => out.push('-'),
                '²' => out.push_str("^2"),
                // Eigenmath assigns with `=`: only solve() may contain one.
                '=' | '>' | '<' | '"' | ';' => return Err(MathErr::Syntax),
                c if c.is_ascii() => out.push(c),
                _ => return Err(MathErr::Syntax),
            }
        }
        Ok(out)
    }

    fn name<'a>(&self, name: &'a str) -> Result<&'a str, MathErr> {
        Ok(match name {
            "e" => "exp(1)",
            "pi" | "PI" => "pi",
            "ans" | "Ans" => "Ans",
            _ if RESERVED.contains(&name) => return Err(MathErr::UndefinedSymbol),
            // Names Eigenmath doesn't define stay symbols: it returns them unevaluated.
            _ => name,
        })
    }

    fn call(&mut self, name: &str, raw: &[&str]) -> Result<String, MathErr> {
        if name == "solve" {
            return self.solve(raw);
        }
        let args = raw
            .iter()
            .map(|arg| self.expression(arg))
            .collect::<Result<Vec<_>, _>>()?;
        let a = |index: usize| args[index].as_str();
        let per_turn = match self.angle {
            AngleMode::Rad => None,
            AngleMode::Deg => Some(180),
            AngleMode::Grad => Some(200),
        };
        let inverse = |function: &str| match per_turn {
            None => format!("{function}({})", a(0)),
            Some(k) => format!("({function}({}) {k} / pi)", a(0)),
        };
        Ok(match (name, args.len()) {
            ("sin" | "cos" | "tan", 1) => match per_turn {
                None => format!("{name}({})", a(0)),
                Some(k) => format!("{name}(({}) pi / {k})", a(0)),
            },
            ("asin" | "arcsin", 1) => inverse("arcsin"),
            ("acos" | "arccos", 1) => inverse("arccos"),
            ("atan" | "arctan", 1) => inverse("arctan"),
            ("asinh" | "arcsinh", 1) => format!("arcsinh({})", a(0)),
            ("acosh" | "arccosh", 1) => format!("arccosh({})", a(0)),
            ("atanh" | "arctanh", 1) => format!("arctanh({})", a(0)),
            ("ln", 1) => format!("log({})", a(0)),
            ("log" | "log10", 1) => {
                self.base_10 = true;
                format!("(log({}) / log(10))", a(0))
            }
            ("log", 2) => format!("(log({}) / log({}))", a(0), a(1)),
            ("logb", 2) => format!("(log({}) / log({}))", a(1), a(0)),
            ("root", 2) => format!("(({})^(1 / ({})))", a(1), a(0)),
            ("ceil", 1) => format!("ceiling({})", a(0)),
            ("re" | "Re", 1) => format!("real({})", a(0)),
            ("im" | "Im", 1) => format!("imag({})", a(0)),
            ("sign", 1) => format!("sgn({})", a(0)),
            ("comb", 2) => format!("binomial({},{})", a(0), a(1)),
            ("perm", 2) => format!("(({0})! / (({0}) - ({1}))!)", a(0), a(1)),
            ("deriv" | "diff", 2) => format!("d({},{})", a(0), a(1)),
            ("deriv" | "diff", 3) => format!("eval(d({0},{1}),{1},{2})", a(0), a(1), a(2)),
            ("int" | "integral", 2) => format!("integral({},{})", a(0), a(1)),
            ("int" | "integral", 4) => format!("defint({},{},{},{})", a(0), a(1), a(2), a(3)),
            ("sum", 4) => format!("sum({},{},{},{})", a(1), a(2), a(3), a(0)),
            ("prod" | "product", 4) => format!("product({},{},{},{})", a(1), a(2), a(3), a(0)),
            // Eigenmath expands products and powers by itself.
            ("expand", 1) => format!("({})", a(0)),
            (
                "sinh" | "cosh" | "tanh" | "exp" | "sqrt" | "abs" | "arg" | "conj" | "floor"
                | "simplify" | "rationalize" | "float" | "det" | "inv" | "transpose"
                | "numerator" | "denominator" | "erf" | "erfc" | "tgamma" | "lgamma" | "polar"
                | "rect" | "mag" | "real" | "imag" | "sgn" | "ceiling" | "binomial",
                1,
            )
            | ("mod" | "binomial", 2)
            | ("d" | "integral" | "roots" | "nroots", 1..=2)
            | ("taylor", 3..=4)
            | ("defint", 4..) => format!("{name}({})", args.join(",")),
            _ => return Err(MathErr::UndefinedSymbol),
        })
    }

    /// solve(a = b, x): exact rational roots, else numerical ones.
    fn solve(&mut self, raw: &[&str]) -> Result<String, MathErr> {
        let (equation, variable) = match raw {
            [equation] => (*equation, "x"),
            [equation, variable] => (*equation, variable.trim()),
            _ => return Err(MathErr::InvalidArgCount),
        };
        if !variable.chars().all(is_name) || variable.is_empty() {
            return Err(MathErr::Syntax);
        }
        let polynomial = match equation.split_once('=') {
            Some((left, right)) => format!("({}) - ({})", self.expression(left)?, self.expression(right)?),
            None => self.expression(equation)?,
        };
        let p = format!("({polynomial})");
        let x = variable;
        // The quadratic formula, for irrational and complex roots. `test` gives nil (no output)
        // when p isn't of degree 2.
        self.fallbacks.push(format!(
            "lcsolvea = 1/2 d({p},{x},2)\n\
             lcsolveb = eval(d({p},{x}),{x},0)\n\
             lcsolvec = eval({p},{x},0)\n\
             lcsolved = sqrt(lcsolveb^2 - 4 lcsolvea lcsolvec)\n\
             test(d({p},{x},3) == 0 and not(lcsolvea == 0), \
             ((-lcsolveb - lcsolved) / (2 lcsolvea), (-lcsolveb + lcsolved) / (2 lcsolvea)), nil)"
        ));
        self.fallbacks.push(format!("nroots({p},{x})"));
        Ok(format!("roots({p},{x})"))
    }
}

/// Turns Eigenmath's output into Calcul's notation: `2 3^(1/2)` becomes `2√3`, `pi` `π`...
pub fn from_eigenmath(text: &str) -> String {
    let text = text
        .replace("exp(1)", "e")
        .replace("(log(2) + log(5))", "log(10)")
        .replace("log(2) + log(5)", "log(10)");
    let text = roots_to_radicals(&text);
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(c) = rest.chars().next() {
        if is_name_start(c) {
            let length = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            out.push_str(match &rest[..length] {
                "pi" => "π",
                "log" => "ln",
                "arcsin" => "asin",
                "arccos" => "acos",
                "arctan" => "atan",
                "arcsinh" => "asinh",
                "arccosh" => "acosh",
                "arctanh" => "atanh",
                "real" => "Re",
                "imag" => "Im",
                "sgn" => "sign",
                "ceiling" => "ceil",
                name => name,
            });
            rest = &rest[length..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        if c != ' ' {
            out.push(c);
            continue;
        }
        // Eigenmath writes products as `a b`, and spaces around + - / =.
        let before = out.chars().last().unwrap_or(' ');
        let after = rest.chars().next().unwrap_or(' ');
        if "+-/=,( ".contains(before) || "+-/=,) ".contains(after) {
            out.push(' ');
        } else if is_coefficient(&out) && (after.is_alphabetic() || after == '√' || after == '(') {
            // 2x, 2√3, 2π, 2(x + 1)
        } else {
            out.push('·');
        }
    }
    out
}

/// True if `result` (Calcul's notation) still has free variables, like `2x + 1`: it has no
/// decimal value then.
pub fn has_variables(result: &str) -> bool {
    let mut rest = result;
    while let Some(c) = rest.chars().next() {
        if is_name_start(c) {
            let length = rest.find(|c| !is_name(c)).unwrap_or(rest.len());
            let name = &rest[..length];
            rest = &rest[length..];
            if !rest.starts_with('(') && name != "e" && name != "i" {
                return true;
            }
            continue;
        }
        rest = &rest[c.len_utf8()..];
    }
    false
}

/// True if `text` ends with a number that starts a term, like the 2 of `x + 2`: not the 2 of
/// `1/2` (`1/2·i`, not `1/2i`), `√2` or `x^2`.
fn is_coefficient(text: &str) -> bool {
    let before = text.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    before.len() < text.len() && (before.is_empty() || before.ends_with([' ', '(', ',', '-']))
}

/// Rewrites `base^(1/2)` as `√base`.
fn roots_to_radicals(text: &str) -> String {
    const HALF: &str = "^(1/2)";
    let mut out = String::new();
    let mut rest = text;
    while let Some(index) = rest.find(HALF) {
        out.push_str(&rest[..index]);
        rest = &rest[index + HALF.len()..];
        let base_start = base_start(&out);
        let base = out[base_start..].to_string();
        out.truncate(base_start);
        out.push('√');
        let simple = base.chars().all(|c| is_name(c) || c == '.');
        if simple || (base.starts_with('(') && matching_close(&base) == Some(base.len() - 1)) {
            out.push_str(&base);
        } else {
            out.push_str(&format!("({base})"));
        }
    }
    out.push_str(rest);
    out
}

/// Where the operand that ends `text` starts: a number, a name, `(...)` or `name(...)`.
fn base_start(text: &str) -> usize {
    let mut start = text.len();
    if text.ends_with(')') {
        let mut depth = 0;
        for (index, c) in text.char_indices().rev() {
            match c {
                ')' => depth += 1,
                '(' => {
                    depth -= 1;
                    if depth == 0 {
                        start = index;
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    text[..start]
        .char_indices()
        .rev()
        .take_while(|&(_, c)| is_name(c) || c == '.')
        .last()
        .map_or(start, |(index, _)| index)
}

fn matching_close(text: &str) -> Option<usize> {
    let mut depth = 0;
    for (index, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

/// factor(n) for an integer n below 10^12, which this Eigenmath version can't do: `2^3·3^2·5`.
pub fn factor_integer(input: &str) -> Option<String> {
    let argument = input.trim().strip_prefix("factor(")?.strip_suffix(')')?.trim();
    if argument.is_empty() || !argument.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut n: u64 = argument.parse().ok()?;
    if n >= 1_000_000_000_000 {
        return None; // trial division would take too long
    }
    if n < 2 {
        return Some(n.to_string());
    }
    let mut out = String::new();
    let mut push = |prime: u64, power: u32| {
        if !out.is_empty() {
            out.push('·');
        }
        out.push_str(&prime.to_string());
        if power > 1 {
            out.push_str(&format!("^{power}"));
        }
    };
    let mut prime = 2;
    while prime * prime <= n {
        let mut power = 0;
        while n.is_multiple_of(prime) {
            n /= prime;
            power += 1;
        }
        if power > 0 {
            push(prime, power);
        }
        prime += if prime == 2 { 1 } else { 2 };
    }
    if n > 1 {
        push(n, 1);
    }
    Some(out)
}
