// SPDX-License-Identifier: GPL-3.0-only
#![no_std]

extern crate alloc;

use alloc::string::String;

include!(concat!(env!("OUT_DIR"), "/primetab.rs"));

#[used]
#[unsafe(link_section = ".librecalc_math_keep")]
static KEEP_NUMERIC: (
    fn(&librecalc_numeric::Expr, &[f64]) -> f64,
    fn(&str, &librecalc_numeric::Names, librecalc_numeric::Angle)
        -> Result<librecalc_numeric::Expr, librecalc_numeric::Error>,
    fn(&str, librecalc_numeric::Angle) -> Option<f64>,
    fn(&mut [f64]),
    fn(f64, usize) -> String,
    fn(f64) -> String,
    fn(f64, usize) -> String,
    fn(f64, usize) -> String,
    fn(&str) -> Result<f64, core::num::ParseFloatError>,
) = (
    librecalc_numeric::Expr::eval,
    librecalc_numeric::parse,
    librecalc_numeric::value_of,
    librecalc_numeric::sort_f64,
    librecalc_numeric::format,
    librecalc_numeric::format_g,
    librecalc_numeric::format_fixed,
    librecalc_numeric::format_exp,
    librecalc_numeric::parse_float,
);

use core::alloc::{GlobalAlloc, Layout};
use core::fmt::Write;
use core::panic::PanicInfo;
use librecalc_math::abi::*;
use librecalc_math::arena::Arena;
use librecalc_math::{bytecode, calculus, diff, exact, linalg, numeric, parser, simplify, solvers, stats_prob, vm};

/// Allocates on the heap of the app that calls the library: a kernel allocation per `Vec` would
/// cost a 4 KiB page each, out of 112 for the whole system.
struct AppHeap;

unsafe impl GlobalAlloc for AppHeap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        unsafe { ((*librecalc_abi::app::APP_HEAP).alloc)(layout) }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe { ((*librecalc_abi::app::APP_HEAP).dealloc)(pointer, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: AppHeap = AppHeap;

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    loop {}
}

#[inline]
unsafe fn arena_mut(ctx: &mut MathContext) -> &mut Arena {
    unsafe { &mut *ctx.arena_ptr }
}

#[inline]
unsafe fn arena_ref(ctx: &MathContext) -> &Arena {
    unsafe { &*ctx.arena_ptr }
}

struct SliceWriter<'a> {
    buf: &'a mut [u8],
    pos: usize,
}

impl Write for SliceWriter<'_> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let bytes = s.as_bytes();
        let avail = self.buf.len().saturating_sub(self.pos);
        let len = bytes.len().min(avail);
        self.buf[self.pos..self.pos + len].copy_from_slice(&bytes[..len]);
        self.pos += len;
        Ok(())
    }
}

fn impl_reset_arena(ctx: &mut MathContext) {
    unsafe { arena_mut(ctx).clear() };
}

fn impl_parse(ctx: &mut MathContext, expr: &str) -> Result<ExprId, MathErr> {
    parser::parse_into(unsafe { arena_mut(ctx) }, expr)
}

fn impl_simplify(ctx: &mut MathContext, id: ExprId) -> Result<ExprId, MathErr> {
    simplify::simplify_node(unsafe { arena_mut(ctx) }, id)
}

fn impl_differentiate(ctx: &mut MathContext, id: ExprId, var: &str) -> Result<ExprId, MathErr> {
    diff::differentiate(unsafe { arena_mut(ctx) }, id, var)
}

fn impl_format_expr(ctx: &MathContext, id: ExprId, out: &mut [u8]) -> usize {
    let mut w = SliceWriter { buf: out, pos: 0 };
    let _ = unsafe { arena_ref(ctx) }.format(id, &mut w);
    w.pos
}

fn impl_eval_exact(ctx: &MathContext, id: ExprId, settings: &EvalSettings) -> Result<Scalar, MathErr> {
    vm::eval_ast(unsafe { arena_ref(ctx) }, id, &ctx.vars, ctx.ans, None, settings, true)
}

fn impl_eval_approx(ctx: &MathContext, id: ExprId, settings: &EvalSettings) -> Result<Scalar, MathErr> {
    vm::eval_ast(unsafe { arena_ref(ctx) }, id, &ctx.vars, ctx.ans, None, settings, false)
}

fn impl_format_scalar(val: &Scalar, settings: &EvalSettings, exact: bool, out: &mut [u8]) -> usize {
    let mut w = SliceWriter { buf: out, pos: 0 };
    match *val {
        Scalar::Undefined => { let _ = write!(w, "Indéfini"); }
        Scalar::Rational(n, 1) if exact => { let _ = write!(w, "{}", n); }
        Scalar::Rational(n, d) if exact => { let _ = write!(w, "{}/{}", n, d); }
        Scalar::Complex(re, im) => {
            if settings.complex == ComplexFormat::Polar {
                let r = libm::hypot(re, im);
                let mut theta = libm::atan2(im, re);
                theta = match settings.angle {
                    AngleMode::Deg => theta * (180.0 / core::f64::consts::PI),
                    AngleMode::Grad => theta * (200.0 / core::f64::consts::PI),
                    AngleMode::Rad => theta,
                };
                let _ = write!(w, "{:.6}*e^({:.6}i)", r, theta);
            } else {
                let _ = write!(w, "{:.8}", re);
                if im >= 0.0 { let _ = write!(w, "+"); }
                let _ = write!(w, "{:.8}i", im);
            }
        }
        other => {
            let x = other.as_f64();
            if x.is_nan() { let _ = write!(w, "Math Error"); }
            else if x.is_infinite() { let _ = write!(w, "{}", if x > 0.0 { "∞" } else { "-∞" }); }
            else {
                let _ = write!(w, "{:.10}", x);
                while w.pos > 0 && w.buf[..w.pos].contains(&b'.') && w.buf[w.pos - 1] == b'0' {
                    w.pos -= 1;
                }
                if w.pos > 0 && w.buf[w.pos - 1] == b'.' {
                    w.pos -= 1;
                }
            }
        }
    }
    w.pos
}

fn impl_set_var(ctx: &mut MathContext, name: &str, val: Scalar) -> Result<(), MathErr> {
    if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() {
        ctx.vars[(name.as_bytes()[0] - b'A') as usize] = val;
        Ok(())
    } else {
        Err(MathErr::UndefinedSymbol)
    }
}

fn impl_get_var(ctx: &MathContext, name: &str) -> Option<Scalar> {
    if name.len() == 1 && name.as_bytes()[0].is_ascii_uppercase() {
        Some(ctx.vars[(name.as_bytes()[0] - b'A') as usize])
    } else {
        None
    }
}

fn impl_set_ans(ctx: &mut MathContext, val: Scalar) { ctx.ans = val; }
fn impl_get_ans(ctx: &MathContext) -> Scalar { ctx.ans }

fn impl_compile(ctx: &MathContext, id: ExprId, out: &mut CompiledFn) -> Result<(), MathErr> {
    bytecode::compile_expr(unsafe { arena_ref(ctx) }, id, out)
}

fn impl_run_f64(ctx: &MathContext, func: &CompiledFn, x: f64, y: f64, n: f64, angle: AngleMode) -> f64 {
    vm::exec_vm(func, &ctx.vars, ctx.ans, x, y, n, 0.0, 0.0, angle)
}

fn impl_run_seq(ctx: &MathContext, func: &CompiledFn, u_prev: f64, u_prev2: f64, n: i32) -> f64 {
    vm::exec_vm(func, &ctx.vars, ctx.ans, n as f64, 0.0, n as f64, u_prev, u_prev2, AngleMode::Rad)
}

fn impl_num_derivative(ctx: &MathContext, func: &CompiledFn, x: f64, order: u8, angle: AngleMode) -> f64 {
    let h = 1e-5 * (1.0 + libm::fabs(x));
    let f = |t: f64| impl_run_f64(ctx, func, t, 0.0, 0.0, angle);
    if order <= 1 {
        (f(x + h) - f(x - h)) / (2.0 * h)
    } else {
        (f(x + h) - 2.0 * f(x) + f(x - h)) / (h * h)
    }
}

fn impl_num_integral(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, angle: AngleMode) -> f64 {
    calculus::integrate_fn(a, b, |t| impl_run_f64(ctx, func, t, 0.0, 0.0, angle))
}

fn impl_find_root(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, angle: AngleMode) -> Option<f64> {
    calculus::brent_root(a, b, |t| impl_run_f64(ctx, func, t, 0.0, 0.0, angle))
}

fn impl_find_extremum(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, find_max: bool, angle: AngleMode) -> Option<f64> {
    calculus::golden_extremum(a, b, find_max, |t| impl_run_f64(ctx, func, t, 0.0, 0.0, angle))
}

fn impl_register_cas(ctx: &mut MathContext, backend: ExternalCasFn) {
    ctx.cas_hook = Some(backend);
}

fn impl_eval_cas_raw(ctx: &mut MathContext, input: &str, out_buf: &mut [u8]) -> Result<usize, MathErr> {
    if let Some(cas) = ctx.cas_hook {
        return cas(input, out_buf);
    }
    impl_reset_arena(ctx);
    let id = impl_parse(ctx, input)?;
    let simp = impl_simplify(ctx, id)?;
    Ok(impl_format_expr(ctx, simp, out_buf))
}

#[unsafe(no_mangle)]
#[unsafe(link_section = ".librecalc_math_table")]
static LIBRECALC_MATH_TABLE: MathTable = MathTable {
    reset_arena: impl_reset_arena,
    parse: impl_parse,
    simplify: impl_simplify,
    differentiate: impl_differentiate,
    format_expr: impl_format_expr,
    eval_exact: impl_eval_exact,
    eval_approx: impl_eval_approx,
    format_scalar: impl_format_scalar,
    set_var: impl_set_var,
    get_var: impl_get_var,
    set_ans: impl_set_ans,
    get_ans: impl_get_ans,
    compile: impl_compile,
    run_f64: impl_run_f64,
    run_seq: impl_run_seq,
    num_derivative: impl_num_derivative,
    num_integral: impl_num_integral,
    find_root: impl_find_root,
    find_extremum: impl_find_extremum,
    solve_poly: solvers::solve_polynomial,
    solve_linear: solvers::solve_linear_system,
    mat_mul: linalg::mat_mul,
    mat_det: linalg::mat_det,
    mat_inv: linalg::mat_inv,
    mat_rref: linalg::mat_rref,
    stats_1d: stats_prob::compute_stats_1d,
    regression: stats_prob::compute_regression,
    normal_pdf: stats_prob::normal_pdf,
    normal_cdf: stats_prob::normal_cdf,
    normal_inv: stats_prob::normal_inv,
    binomial_pmf: stats_prob::binomial_pmf,
    binomial_cdf: stats_prob::binomial_cdf,
    poisson_pmf: stats_prob::poisson_pmf,
    poisson_cdf: stats_prob::poisson_cdf,
    student_cdf: stats_prob::student_cdf,
    chi2_cdf: stats_prob::chi2_cdf,
    register_cas_backend: impl_register_cas,
    eval_cas_raw: impl_eval_cas_raw,
    solve_positive_integer_nullspace: exact::solve_positive_integer_nullspace,
    real_operation: numeric::real_operation,
};
