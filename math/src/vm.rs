// SPDX-License-Identifier: GPL-3.0-only
use crate::abi::{AngleMode, CompiledFn, EvalSettings, ExprId, MathErr, Scalar};
use crate::arena::{Arena, FuncId, Node};
use crate::bytecode::{decode_op, OpCode};
use crate::simplify::gcd_u64;
use libm::{
    acos, asin, atan, ceil, cos, cosh, exp, fabs, floor, log, log10, pow, round, sin, sinh, sqrt,
    tan, tanh, tgamma, trunc,
};

const MAX_EXACT_F64_INTEGER: f64 = 9_007_199_254_740_992.0;

#[inline]
fn to_rad(x: f64, angle: AngleMode) -> f64 {
    match angle {
        AngleMode::Rad => x,
        AngleMode::Deg => x * (core::f64::consts::PI / 180.0),
        AngleMode::Grad => x * (core::f64::consts::PI / 200.0),
    }
}

#[inline]
fn from_rad(x: f64, angle: AngleMode) -> f64 {
    match angle {
        AngleMode::Rad => x,
        AngleMode::Deg => x * (180.0 / core::f64::consts::PI),
        AngleMode::Grad => x * (200.0 / core::f64::consts::PI),
    }
}

/// Exécution haute fréquence du Bytecode pour Grapheur / Suites / Intégration
pub fn exec_vm(
    func: &CompiledFn,
    vars: &[Scalar; 26],
    ans: Scalar,
    x: f64,
    y: f64,
    n: f64,
    u_prev: f64,
    u_prev2: f64,
    angle: AngleMode,
) -> f64 {
    let mut stack = [0.0f64; 32];
    let mut sp = 0usize;
    let mut pc = 0usize;
    let len = func.len as usize;

    while pc < len {
        let (op, data) = decode_op(func.ops[pc]);
        pc += 1;
        match op {
            x_op if x_op == OpCode::PushF64 as u8 => {
                if pc >= len || sp >= stack.len() {
                    return f64::NAN;
                }
                stack[sp] = f64::from_bits(func.ops[pc]);
                sp += 1;
                pc += 1;
            }
            x_op if x_op == OpCode::PushVar as u8 => {
                if sp >= stack.len() {
                    return f64::NAN;
                }
                stack[sp] = match data {
                    0..=25 => vars[data as usize].as_f64(),
                    26 => x,
                    27 => y,
                    28 => n,
                    29 => ans.as_f64(),
                    30 => u_prev,
                    31 => u_prev2,
                    _ => f64::NAN,
                };
                sp += 1;
            }
            x_op if x_op == OpCode::Neg as u8 => {
                if sp == 0 {
                    return f64::NAN;
                }
                stack[sp - 1] = -stack[sp - 1];
            }
            x_op if x_op == OpCode::Fact as u8 => {
                if sp == 0 {
                    return f64::NAN;
                }
                let v = stack[sp - 1];
                if !v.is_finite() || v < 0.0 || v != trunc(v) {
                    return f64::NAN;
                }
                stack[sp - 1] = tgamma(v + 1.0);
            }
            x_op if x_op == OpCode::Add as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                stack[sp - 1] += stack[sp];
            }
            x_op if x_op == OpCode::Sub as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                stack[sp - 1] -= stack[sp];
            }
            x_op if x_op == OpCode::Mul as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                stack[sp - 1] *= stack[sp];
            }
            x_op if x_op == OpCode::Div as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                stack[sp - 1] /= stack[sp];
            }
            x_op if x_op == OpCode::Pow as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                stack[sp - 1] = pow(stack[sp - 1], stack[sp]);
            }
            x_op if x_op == OpCode::Call1 as u8 => {
                if sp == 0 {
                    return f64::NAN;
                }
                let a = stack[sp - 1];
                stack[sp - 1] = eval_func1_f64(data, a, angle);
            }
            x_op if x_op == OpCode::Call2 as u8 => {
                if sp < 2 {
                    return f64::NAN;
                }
                sp -= 1;
                let (a, b) = (stack[sp - 1], stack[sp]);
                stack[sp - 1] = eval_func2_f64(data, a, b);
            }
            _ => return f64::NAN,
        }
    }
    if sp == 1 {
        stack[0]
    } else {
        f64::NAN
    }
}

fn eval_func1_f64(fid: u8, a: f64, angle: AngleMode) -> f64 {
    match fid {
        x if x == FuncId::Sin as u8 => sin(to_rad(a, angle)),
        x if x == FuncId::Cos as u8 => cos(to_rad(a, angle)),
        x if x == FuncId::Tan as u8 => tan(to_rad(a, angle)),
        x if x == FuncId::Asin as u8 => from_rad(asin(a), angle),
        x if x == FuncId::Acos as u8 => from_rad(acos(a), angle),
        x if x == FuncId::Atan as u8 => from_rad(atan(a), angle),
        x if x == FuncId::Sinh as u8 => sinh(a),
        x if x == FuncId::Cosh as u8 => cosh(a),
        x if x == FuncId::Tanh as u8 => tanh(a),
        x if x == FuncId::Ln as u8 => log(a),
        x if x == FuncId::Log10 as u8 => log10(a),
        x if x == FuncId::Exp as u8 => exp(a),
        x if x == FuncId::Sqrt as u8 => sqrt(a),
        x if x == FuncId::Abs as u8 => fabs(a),
        x if x == FuncId::Sign as u8 => {
            if a.is_nan() {
                f64::NAN
            } else if a > 0.0 {
                1.0
            } else if a < 0.0 {
                -1.0
            } else {
                0.0
            }
        }
        x if x == FuncId::Floor as u8 => floor(a),
        x if x == FuncId::Ceil as u8 => ceil(a),
        x if x == FuncId::Round as u8 => round(a),
        x if x == FuncId::Frac as u8 => a - trunc(a),
        _ => f64::NAN,
    }
}

fn eval_func2_f64(fid: u8, a: f64, b: f64) -> f64 {
    match fid {
        x if x == FuncId::LogBase as u8 => {
            if a > 0.0 && a != 1.0 && b > 0.0 {
                log(b) / log(a)
            } else {
                f64::NAN
            }
        }
        x if x == FuncId::RootN as u8 => {
            if !a.is_finite() || a == 0.0 || !b.is_finite() {
                f64::NAN
            } else if b < 0.0 && a == trunc(a) && fabs(a) <= MAX_EXACT_F64_INTEGER {
                let degree = fabs(a) as u64;
                if degree % 2 == 1 {
                    -pow(-b, 1.0 / a)
                } else {
                    f64::NAN
                }
            } else {
                pow(b, 1.0 / a)
            }
        }
        x if x == FuncId::Gcd as u8 => match (unsigned_integer(a), unsigned_integer(b)) {
            (Some(a), Some(b)) => gcd_u64(a, b) as f64,
            _ => f64::NAN,
        },
        x if x == FuncId::Lcm as u8 => match (unsigned_integer(a), unsigned_integer(b)) {
            (Some(0), Some(_)) | (Some(_), Some(0)) => 0.0,
            (Some(a), Some(b)) => (a / gcd_u64(a, b))
                .checked_mul(b)
                .map_or(f64::NAN, |value| value as f64),
            _ => f64::NAN,
        },
        x if x == FuncId::Comb as u8 => {
            if let (Some(n), Some(k)) = (nonnegative_integer(a), nonnegative_integer(b)) {
                if k > n {
                    return 0.0;
                }
                let k = k.min(n - k);
                let mut r = 1u128;
                for i in 0..k {
                    let Some(product) = r.checked_mul(u128::from(n - i)) else {
                        return f64::NAN;
                    };
                    r = product / u128::from(i + 1);
                    if r > u128::from(u64::MAX) {
                        return f64::NAN;
                    }
                }
                r as f64
            } else {
                f64::NAN
            }
        }
        x if x == FuncId::Perm as u8 => {
            if let (Some(n), Some(k)) = (nonnegative_integer(a), nonnegative_integer(b)) {
                if k > n {
                    return 0.0;
                }
                let mut r = 1u64;
                for i in 0..k {
                    let Some(product) = r.checked_mul(n - i) else {
                        return f64::NAN;
                    };
                    r = product;
                }
                r as f64
            } else {
                f64::NAN
            }
        }
        _ => f64::NAN,
    }
}

fn nonnegative_integer(value: f64) -> Option<u64> {
    (value.is_finite() && value >= 0.0 && value <= MAX_EXACT_F64_INTEGER && value == trunc(value))
        .then_some(value as u64)
}

fn unsigned_integer(value: f64) -> Option<u64> {
    nonnegative_integer(fabs(value))
}

/// Évaluation exacte (Rationnels + Complexes) sur l'AST
pub fn eval_ast(
    arena: &Arena,
    id: ExprId,
    vars: &[Scalar; 26],
    ans: Scalar,
    local: Option<(&str, f64)>,
    settings: &EvalSettings,
    exact: bool,
) -> Result<Scalar, MathErr> {
    let node = arena.get(id).ok_or(MathErr::Syntax)?;
    match node {
        Node::Int(n) => Ok(if exact {
            Scalar::Rational(*n, 1)
        } else {
            Scalar::Real(*n as f64)
        }),
        Node::Rational(n, d) => Ok(if exact {
            Scalar::Rational(*n, *d)
        } else {
            Scalar::Real((*n as f64) / (*d as f64))
        }),
        Node::Float(x) => Ok(Scalar::Real(*x)),
        Node::ConstPi => Ok(Scalar::Real(core::f64::consts::PI)),
        Node::ConstE => Ok(Scalar::Real(core::f64::consts::E)),
        Node::ConstI => Ok(Scalar::Complex(0.0, 1.0)),
        Node::Var(buf, len) => {
            let name = core::str::from_utf8(&buf[..*len as usize]).unwrap_or("");
            if let Some((lvar, lval)) = local {
                if name == lvar {
                    return Ok(Scalar::Real(lval));
                }
            }
            if name == "Ans" {
                return Ok(ans);
            }
            if name == "x" {
                return Ok(vars[(b'X' - b'A') as usize]);
            }
            if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() {
                return Ok(vars[(name.as_bytes()[0] - b'A') as usize]);
            }
            Err(MathErr::UndefinedSymbol)
        }
        Node::Neg(a) => {
            let v = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            Ok(match v {
                Scalar::Rational(n, d) => n
                    .checked_neg()
                    .map_or(Scalar::Real(-(n as f64) / (d as f64)), |nn| {
                        Scalar::Rational(nn, d)
                    }),
                Scalar::Real(x) => Scalar::Real(-x),
                Scalar::Complex(r, i) => Scalar::Complex(-r, -i),
                Scalar::Undefined => Scalar::Undefined,
            })
        }
        Node::Add(a, b) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            let vb = eval_ast(arena, *b, vars, ans, local, settings, exact)?;
            Ok(scalar_add(va, vb))
        }
        Node::Sub(a, b) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            let vb = eval_ast(arena, *b, vars, ans, local, settings, exact)?;
            let neg_vb = match vb {
                Scalar::Rational(n, d) => n
                    .checked_neg()
                    .map_or(Scalar::Real(-(n as f64) / (d as f64)), |value| {
                        Scalar::Rational(value, d)
                    }),
                Scalar::Real(x) => Scalar::Real(-x),
                Scalar::Complex(r, i) => Scalar::Complex(-r, -i),
                Scalar::Undefined => Scalar::Undefined,
            };
            Ok(scalar_add(va, neg_vb))
        }
        Node::Mul(a, b) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            let vb = eval_ast(arena, *b, vars, ans, local, settings, exact)?;
            Ok(scalar_mul(va, vb))
        }
        Node::Div(a, b) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            let vb = eval_ast(arena, *b, vars, ans, local, settings, exact)?;
            Ok(scalar_div(va, vb))
        }
        Node::Pow(a, b) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?;
            let vb = eval_ast(arena, *b, vars, ans, local, settings, exact)?;
            Ok(scalar_pow(va, vb))
        }
        Node::Fact(a) => {
            let va = eval_ast(arena, *a, vars, ans, local, settings, exact)?.as_f64();
            if !va.is_finite() || va < 0.0 || va != trunc(va) {
                return Err(MathErr::DomainError);
            }
            if exact && fabs(va - round(va)) < 1e-9 && va <= 20.0 {
                let mut acc = 1i64;
                for k in 2..=(round(va) as i64) {
                    acc *= k;
                }
                Ok(Scalar::Rational(acc, 1))
            } else {
                Ok(Scalar::Real(tgamma(va + 1.0)))
            }
        }
        Node::Call(FuncId::Sqrt, args) if args.len() == 1 => {
            let v = eval_ast(arena, args[0], vars, ans, local, settings, exact)?;
            let x = v.as_f64();
            if x < 0.0 {
                Ok(Scalar::Complex(0.0, sqrt(-x)))
            } else {
                Ok(Scalar::Real(sqrt(x)))
            }
        }
        Node::Call(FuncId::Abs, args) if args.len() == 1 => {
            let (r, i) = eval_ast(arena, args[0], vars, ans, local, settings, exact)?.as_complex();
            Ok(Scalar::Real(libm::hypot(r, i)))
        }
        Node::Call(FuncId::Arg, args) if args.len() == 1 => {
            let (r, i) = eval_ast(arena, args[0], vars, ans, local, settings, exact)?.as_complex();
            Ok(Scalar::Real(from_rad(libm::atan2(i, r), settings.angle)))
        }
        Node::Call(FuncId::Re, args) if args.len() == 1 => Ok(Scalar::Real(
            eval_ast(arena, args[0], vars, ans, local, settings, exact)?
                .as_complex()
                .0,
        )),
        Node::Call(FuncId::Im, args) if args.len() == 1 => Ok(Scalar::Real(
            eval_ast(arena, args[0], vars, ans, local, settings, exact)?
                .as_complex()
                .1,
        )),
        Node::Call(FuncId::Conj, args) if args.len() == 1 => {
            let (r, i) = eval_ast(arena, args[0], vars, ans, local, settings, exact)?.as_complex();
            Ok(Scalar::Complex(r, -i))
        }
        Node::Call(FuncId::Deriv, args) if args.len() == 3 => {
            let var_name = match arena.get(args[1]) {
                Some(Node::Var(buf, len)) => {
                    core::str::from_utf8(&buf[..*len as usize]).unwrap_or("x")
                }
                _ => return Err(MathErr::Syntax),
            };
            let pt = eval_ast(arena, args[2], vars, ans, local, settings, false)?.as_f64();
            let h = 1e-6 * (1.0 + fabs(pt));
            let f_plus = eval_ast(
                arena,
                args[0],
                vars,
                ans,
                Some((var_name, pt + h)),
                settings,
                false,
            )?
            .as_f64();
            let f_minus = eval_ast(
                arena,
                args[0],
                vars,
                ans,
                Some((var_name, pt - h)),
                settings,
                false,
            )?
            .as_f64();
            Ok(Scalar::Real((f_plus - f_minus) / (2.0 * h)))
        }
        Node::Call(FuncId::Integral, args) if args.len() == 4 => {
            let var_name = match arena.get(args[1]) {
                Some(Node::Var(buf, len)) => {
                    core::str::from_utf8(&buf[..*len as usize]).unwrap_or("x")
                }
                _ => return Err(MathErr::Syntax),
            };
            let a = eval_ast(arena, args[2], vars, ans, local, settings, false)?.as_f64();
            let b = eval_ast(arena, args[3], vars, ans, local, settings, false)?.as_f64();
            let res = crate::calculus::integrate_fn(a, b, |t| {
                eval_ast(
                    arena,
                    args[0],
                    vars,
                    ans,
                    Some((var_name, t)),
                    settings,
                    false,
                )
                .map(|s| s.as_f64())
                .unwrap_or(f64::NAN)
            });
            Ok(Scalar::Real(res))
        }
        Node::Call(FuncId::Sum | FuncId::Prod, args) if args.len() == 4 => {
            let is_sum = matches!(node, Node::Call(FuncId::Sum, _));
            let var_name = match arena.get(args[1]) {
                Some(Node::Var(buf, len)) => {
                    core::str::from_utf8(&buf[..*len as usize]).unwrap_or("n")
                }
                _ => return Err(MathErr::Syntax),
            };
            let raw_a = eval_ast(arena, args[2], vars, ans, local, settings, false)?.as_f64();
            let raw_b = eval_ast(arena, args[3], vars, ans, local, settings, false)?.as_f64();
            if !raw_a.is_finite() || !raw_b.is_finite() {
                return Err(MathErr::DomainError);
            }
            let a = round(raw_a) as i64;
            let b = round(raw_b) as i64;
            if (i128::from(b) - i128::from(a)).abs() > 10_000 {
                return Err(MathErr::DomainError);
            }
            let mut acc = if is_sum {
                Scalar::Rational(0, 1)
            } else {
                Scalar::Rational(1, 1)
            };
            for k in a..=b {
                let term = eval_ast(
                    arena,
                    args[0],
                    vars,
                    ans,
                    Some((var_name, k as f64)),
                    settings,
                    exact,
                )?;
                acc = if is_sum {
                    scalar_add(acc, term)
                } else {
                    scalar_mul(acc, term)
                };
            }
            Ok(acc)
        }
        Node::Call(f, args) => {
            if args.len() == 1 {
                let a = eval_ast(arena, args[0], vars, ans, local, settings, false)?.as_f64();
                Ok(Scalar::Real(eval_func1_f64(*f as u8, a, settings.angle)))
            } else if args.len() == 2 {
                let a = eval_ast(arena, args[0], vars, ans, local, settings, false)?.as_f64();
                let b = eval_ast(arena, args[1], vars, ans, local, settings, false)?.as_f64();
                Ok(Scalar::Real(eval_func2_f64(*f as u8, a, b)))
            } else {
                Err(MathErr::InvalidArgCount)
            }
        }
    }
}

fn norm_rat(mut n: i64, mut d: i64) -> Scalar {
    if d == 0 {
        return Scalar::Undefined;
    }
    if n == 0 {
        return Scalar::Rational(0, 1);
    }
    if d < 0 {
        let (Some(normalized_n), Some(normalized_d)) = (n.checked_neg(), d.checked_neg()) else {
            return Scalar::Real((n as f64) / (d as f64));
        };
        n = normalized_n;
        d = normalized_d;
    }
    let g = gcd_u64(n.unsigned_abs(), d.unsigned_abs()) as i64;
    Scalar::Rational(n / g, d / g)
}

fn scalar_add(a: Scalar, b: Scalar) -> Scalar {
    match (a, b) {
        (Scalar::Rational(n1, d1), Scalar::Rational(n2, d2)) => {
            if let (Some(x), Some(y), Some(d)) =
                (n1.checked_mul(d2), n2.checked_mul(d1), d1.checked_mul(d2))
            {
                if let Some(n) = x.checked_add(y) {
                    return norm_rat(n, d);
                }
            }
            Scalar::Real(a.as_f64() + b.as_f64())
        }
        (Scalar::Complex(_, _), _) | (_, Scalar::Complex(_, _)) => {
            let ((r1, i1), (r2, i2)) = (a.as_complex(), b.as_complex());
            Scalar::Complex(r1 + r2, i1 + i2)
        }
        _ => Scalar::Real(a.as_f64() + b.as_f64()),
    }
}

fn scalar_mul(a: Scalar, b: Scalar) -> Scalar {
    match (a, b) {
        (Scalar::Rational(n1, d1), Scalar::Rational(n2, d2)) => {
            let g1 = gcd_u64(n1.unsigned_abs(), d2.unsigned_abs()) as i64;
            let g2 = gcd_u64(n2.unsigned_abs(), d1.unsigned_abs()) as i64;
            if let (Some(n), Some(d)) = (
                (n1 / g1).checked_mul(n2 / g2),
                (d1 / g2).checked_mul(d2 / g1),
            ) {
                return norm_rat(n, d);
            }
            Scalar::Real(a.as_f64() * b.as_f64())
        }
        (Scalar::Complex(_, _), _) | (_, Scalar::Complex(_, _)) => {
            let ((r1, i1), (r2, i2)) = (a.as_complex(), b.as_complex());
            Scalar::Complex(r1 * r2 - i1 * i2, r1 * i2 + i1 * r2)
        }
        _ => Scalar::Real(a.as_f64() * b.as_f64()),
    }
}

fn scalar_div(a: Scalar, b: Scalar) -> Scalar {
    match (a, b) {
        (_, Scalar::Rational(0, _)) => Scalar::Undefined,
        (Scalar::Rational(n1, d1), Scalar::Rational(n2, d2)) => {
            scalar_mul(Scalar::Rational(n1, d1), Scalar::Rational(d2, n2))
        }
        (Scalar::Complex(_, _), _) | (_, Scalar::Complex(_, _)) => {
            let ((r1, i1), (r2, i2)) = (a.as_complex(), b.as_complex());
            let den = r2 * r2 + i2 * i2;
            Scalar::Complex((r1 * r2 + i1 * i2) / den, (i1 * r2 - r1 * i2) / den)
        }
        _ => Scalar::Real(a.as_f64() / b.as_f64()),
    }
}

fn scalar_pow(a: Scalar, b: Scalar) -> Scalar {
    if let (Scalar::Rational(n, d), Scalar::Rational(e, 1)) = (a, b) {
        let magnitude = e.unsigned_abs();
        if magnitude <= 20 {
            let ue = magnitude as u32;
            let (bn, bd) = if e >= 0 { (n, d) } else { (d, n) };
            if let (Some(rn), Some(rd)) = (bn.checked_pow(ue), bd.checked_pow(ue)) {
                return norm_rat(rn, rd);
            }
        }
    }
    if matches!(a, Scalar::Complex(_, _)) || matches!(b, Scalar::Complex(_, _)) {
        let ((r1, i1), (r2, i2)) = (a.as_complex(), b.as_complex());
        let mag0 = libm::hypot(r1, i1);
        let arg0 = libm::atan2(i1, r1);
        let ln_m = log(mag0);
        let mag = exp(r2 * ln_m - i2 * arg0);
        let ang = i2 * ln_m + r2 * arg0;
        return Scalar::Complex(mag * cos(ang), mag * sin(ang));
    }
    Scalar::Real(pow(a.as_f64(), b.as_f64()))
}
