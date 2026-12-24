// SPDX-License-Identifier: GPL-3.0-only
pub type ExprId = u32;
pub const INVALID_EXPR: ExprId = u32::MAX;

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AngleMode {
    Rad = 0,
    Deg = 1,
    Grad = 2,
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComplexFormat {
    Real = 0,
    Cartesian = 1,
    Polar = 2,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct EvalSettings {
    pub angle: AngleMode,
    pub complex: ComplexFormat,
    pub precision: u8,
}

impl Default for EvalSettings {
    fn default() -> Self {
        Self {
            angle: AngleMode::Rad,
            complex: ComplexFormat::Cartesian,
            precision: 10,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Scalar {
    Undefined,
    Rational(i64, i64),
    Real(f64),
    Complex(f64, f64),
}

#[repr(C)]
pub struct MathContext {
    pub arena_ptr: *mut crate::arena::Arena,
    pub vars: [Scalar; 26],
    pub ans: Scalar,
    pub cas_hook: Option<ExternalCasFn>,
}

impl Scalar {
    pub fn as_f64(self) -> f64 {
        match self {
            Scalar::Undefined => f64::NAN,
            Scalar::Rational(n, d) => (n as f64) / (d as f64),
            Scalar::Real(x) => x,
            Scalar::Complex(r, _) => r,
        }
    }

    pub fn as_complex(self) -> (f64, f64) {
        match self {
            Scalar::Complex(r, i) => (r, i),
            _ => (self.as_f64(), 0.0),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CompiledFn {
    pub len: u16,
    pub ops: [u64; 128],
}

impl Default for CompiledFn {
    fn default() -> Self {
        Self {
            len: 0,
            ops: [0; 128],
        }
    }
}

#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RegKind {
    Linear = 0,       // a*x + b
    Proportional = 1, // a*x
    Quadratic = 2,    // a*x^2 + b*x + c
    Cubic = 3,        // a*x^3 + b*x^2 + c*x + d
    Logarithmic = 4,  // a + b*ln(x)
    Exponential = 5,  // a * b^x
    Power = 6,        // a * x^b
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct RegResult {
    pub coeffs: [f64; 4],
    pub r2: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Stats1D {
    pub count: f64,
    pub mean: f64,
    pub std_dev: f64,
    pub sample_std_dev: f64,
    pub min: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub max: f64,
    pub sum: f64,
    pub sum_sq: f64,
}

#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathErr {
    Ok = 0,
    Syntax = 1,
    UndefinedSymbol = 2,
    DomainError = 3,
    DimensionMismatch = 4,
    SingularMatrix = 5,
    OutOfMemory = 6,
    Overflow = 7,
    InvalidArgCount = 8,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RealOperation {
    Add = 0,
    Subtract = 1,
    Multiply = 2,
    Divide = 3,
    IntegerPower = 4,
}

pub type ExternalCasFn = fn(input: &str, out_buf: &mut [u8]) -> Result<usize, MathErr>;

#[repr(C)]
pub struct MathTable {
    // 1. Arène symbolique & Parsing
    pub reset_arena: fn(ctx: &mut MathContext),
    pub parse: fn(ctx: &mut MathContext, expr: &str) -> Result<ExprId, MathErr>,
    pub simplify: fn(ctx: &mut MathContext, id: ExprId) -> Result<ExprId, MathErr>,
    pub differentiate: fn(ctx: &mut MathContext, id: ExprId, var: &str) -> Result<ExprId, MathErr>,
    pub format_expr: fn(ctx: &MathContext, id: ExprId, out: &mut [u8]) -> usize,

    // 2. Évaluation & Variables globales partagées
    pub eval_exact: fn(ctx: &MathContext, id: ExprId, settings: &EvalSettings) -> Result<Scalar, MathErr>,
    pub eval_approx: fn(ctx: &MathContext, id: ExprId, settings: &EvalSettings) -> Result<Scalar, MathErr>,
    pub format_scalar: fn(val: &Scalar, settings: &EvalSettings, exact: bool, out: &mut [u8]) -> usize,
    pub set_var: fn(ctx: &mut MathContext, name: &str, val: Scalar) -> Result<(), MathErr>,
    pub get_var: fn(ctx: &MathContext, name: &str) -> Option<Scalar>,
    pub set_ans: fn(ctx: &mut MathContext, val: Scalar),
    pub get_ans: fn(ctx: &MathContext) -> Scalar,

    // 3. Compilation Bytecode & VM rapide (Grapheur / Suites / Python)
    pub compile: fn(ctx: &MathContext, id: ExprId, out: &mut CompiledFn) -> Result<(), MathErr>,
    pub run_f64: fn(ctx: &MathContext, func: &CompiledFn, x: f64, y: f64, n: f64, angle: AngleMode) -> f64,
    pub run_seq: fn(ctx: &MathContext, func: &CompiledFn, u_prev: f64, u_prev2: f64, n: i32) -> f64,

    // 4. Analyse numérique
    pub num_derivative: fn(ctx: &MathContext, func: &CompiledFn, x: f64, order: u8, angle: AngleMode) -> f64,
    pub num_integral: fn(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, angle: AngleMode) -> f64,
    pub find_root: fn(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, angle: AngleMode) -> Option<f64>,
    pub find_extremum: fn(ctx: &MathContext, func: &CompiledFn, a: f64, b: f64, find_max: bool, angle: AngleMode) -> Option<f64>,

    // 5. Solveurs algébriques
    pub solve_poly: fn(coeffs: &[f64], roots_out: &mut [Scalar; 3]) -> usize,
    pub solve_linear: fn(rows: u8, cols: u8, aug_matrix: &[f64], sol_out: &mut [f64; 8]) -> Result<u8, MathErr>,

    // 6. Algèbre linéaire (Matrices jusqu'à 8x8)
    pub mat_mul: fn(a_rc: (u8, u8), a: &[f64], b_rc: (u8, u8), b: &[f64], out: &mut [f64; 64]) -> Result<(u8, u8), MathErr>,
    pub mat_det: fn(n: u8, a: &[f64]) -> Result<f64, MathErr>,
    pub mat_inv: fn(n: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr>,
    pub mat_rref: fn(rows: u8, cols: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr>,

    // 7. Statistiques & Régressions
    pub stats_1d: fn(xs: &[f64], weights: &[f64]) -> Stats1D,
    pub regression: fn(xs: &[f64], ys: &[f64], kind: RegKind) -> Result<RegResult, MathErr>,

    // 8. Probabilités
    pub normal_pdf: fn(x: f64, mu: f64, sigma: f64) -> f64,
    pub normal_cdf: fn(x: f64, mu: f64, sigma: f64) -> f64,
    pub normal_inv: fn(p: f64, mu: f64, sigma: f64) -> f64,
    pub binomial_pmf: fn(k: u32, n: u32, p: f64) -> f64,
    pub binomial_cdf: fn(k: u32, n: u32, p: f64) -> f64,
    pub poisson_pmf: fn(k: u32, lambda: f64) -> f64,
    pub poisson_cdf: fn(k: u32, lambda: f64) -> f64,
    pub student_cdf: fn(t: f64, df: f64) -> f64,
    pub chi2_cdf: fn(x: f64, df: f64) -> f64,

    // 9. Passerelle KhiCAS / Giac
    pub register_cas_backend: fn(ctx: &mut MathContext, backend: ExternalCasFn),
    pub eval_cas_raw: fn(ctx: &mut MathContext, input: &str, out_buf: &mut [u8]) -> Result<usize, MathErr>,

    // 10. Extensions ABI (toujours ajouter les nouvelles entrées à la fin)
    pub solve_positive_integer_nullspace:
        fn(rows: u8, cols: u8, matrix: &[i64], output: &mut [i64]) -> usize,
    pub real_operation:
        fn(operation: RealOperation, left: f64, right: f64) -> Result<f64, MathErr>,
}
