# Technical Documentation — `librecalc-math` Engine

`librecalc-math` is a `no_std` symbolic and numerical math engine compiled as a **resident shared library in external flash** (`0x900C_0000`) for LibreCalc (STM32H7).

It is designed to run without global dynamic allocations, without hidden mutable state, and within the strict **4 KiB (1 MPU page)** static RAM limit enforced per client application.

---

## 1. Memory Architecture and ABI

To avoid duplicating mathematical routines across every application (Calculation, Grapher, Solver, Python, etc.) and to comply with the 4 KiB MPU constraint on `.bss`/`.data` sections, the engine is split into three layers:

| Component | Location | Role |
| :--- | :--- | :--- |
| **`librecalc-math-library`** | External flash `0x900C_0000` (256 KiB max) | Contains the actual implementation (parser, simplifier, exact/approx evaluators, formatting). **Zero `.bss`/`.data`**: contains no mutable global variables. |
| **`librecalc-math` (client crate)** | Statically linked into each app | Exposes an ergonomic Rust API and dispatches calls through a function pointer table (`MathTable`) read directly from `0x900C_0000`. |
| **`MathContext` & `Arena`** | Caller application heap (`Box::new`) | All working memory (AST nodes, variables `A–Z`, `Ans`) is allocated inside the client application and passed by pointer to the shared library. |

### Why must the `Arena` be heap-allocated (`Box::new`)?
The LibreCalc kernel rejects any application whose static RAM (`.data` + `.bss`) exceeds `4096` bytes (`PAGE_SIZE`). Because the `librecalc-math` symbolic arena is larger than a single page, each client application must allocate it on its heap (which provides tens of KiB of space) and pass its pointer via `MathContext`.

---

## 2. Integrating into a New Application

### Step 1: Add the dependency in `Cargo.toml`
Add the `librecalc-math` client crate to your application's `Cargo.toml`:

```toml
[dependencies]
librecalc-abi = { path = "../../kernel/abi" }
graphite-ui = { path = "../../ui" }
librecalc-math = { path = "../../math" }
```

### Step 2: Initialize the context and arena on the heap
Inside your application struct (itself heap-allocated via `Box::new(...)`), instantiate the arena and `MathContext`:

```rust
extern crate alloc;

use alloc::boxed::Box;
use librecalc_math::{self as math, EvalSettings, MathContext, Scalar};

struct MyApp {
    _arena: Box<math::Arena>, // Must outlive math_ctx
    ctx: MathContext,
    settings: EvalSettings,
}

impl MyApp {
    fn new() -> Self {
        let mut arena = Box::new(math::Arena::new());
        let arena_ptr: *mut math::Arena = &mut *arena;

        Self {
            _arena: arena,
            ctx: MathContext {
                arena_ptr,
                vars: [Scalar::Rational(0, 1); 26], // Variables A..=Z
                ans: Scalar::Rational(0, 1),         // Last result (Ans)
                cas_hook: None,                      // Optional CAS hook
            },
            settings: EvalSettings::default(),
        }
    }
}
```

> **Important:** Never move `_arena` in memory after storing `arena_ptr` inside `MathContext`. Keeping it inside a `Box<math::Arena>` within your main boxed app struct guarantees a stable memory address for the entire lifetime of the application.

---

## 3. Standard Execution Pipeline

A typical evaluation follows four stages: **Arena Reset → Parsing → Simplification → Evaluation & Formatting**.

```rust
use librecalc_math::{self as math, EvalSettings, MathContext};

fn evaluate_expression(ctx: &mut MathContext, settings: &EvalSettings, input: &str) {
    // 1. Free AST nodes from previous evaluations
    math::reset_arena(ctx);

    // 2. Parse the input string into an AST (ExprId)
    let ast = match math::parse(ctx, input) {
        Ok(id) => id,
        Err(err) => {
            // Handle syntax error (MathErr::Syntax, etc.)
            return;
        }
    };

    // 3. Symbolically simplify the AST (e.g., 2*x + 3*x -> 5*x, deriv(x^2, x) -> 2*x)
    let simp = math::simplify(ctx, ast).unwrap_or(ast);

    // 4. Format the simplified expression into a UTF-8 buffer
    let mut expr_buf = [0u8; 96];
    let expr_len = math::format_expr(ctx, simp, &mut expr_buf);
    let expr_str = core::str::from_utf8(&expr_buf[..expr_len]).unwrap_or("");

    // 5. Exact evaluation (rationals, radicals, complexes, constants)
    if let Ok(exact_val) = math::eval_exact(ctx, simp, settings) {
        // Update the Ans variable
        math::set_ans(ctx, exact_val);

        let mut exact_buf = [0u8; 64];
        let n = math::format_scalar(&exact_val, settings, true, &mut exact_buf);
        let exact_str = core::str::from_utf8(&exact_buf[..n]).unwrap_or("");
    }

    // 6. Approximate numerical evaluation (64-bit floating-point)
    if let Ok(approx_val) = math::eval_approx(ctx, simp, settings) {
        let mut approx_buf = [0u8; 48];
        let n = math::format_scalar(&approx_val, settings, false, &mut approx_buf);
        let approx_str = core::str::from_utf8(&approx_buf[..n]).unwrap_or("");
    }

    // 7. Reset the arena at the end of the cycle
    math::reset_arena(ctx);
}
```

### Use Case: Grapher Application ($y = f(x)$)
To plot a curve $y = f(x)$ without re-parsing the formula on every pixel:
1. Call `math::parse` and `math::simplify` **once** before the plotting loop.
2. For each $x_i$ sample, update variable `X` with `math::set_var(ctx, "X", Scalar::Float(x_i))` and call `math::eval_approx(ctx, simp, settings)`.
3. Call `math::reset_arena(ctx)` only when the user edits the function definition.

---

## 4. Public API Reference

### Core Types

* **`MathContext`**
  * `arena_ptr: *mut Arena` — Pointer to the caller-allocated AST arena.
  * `vars: [Scalar; 26]` — Storage for the 26 global variables (`A` = index 0, ..., `Z` = index 25).
  * `ans: Scalar` — Value stored for the `Ans` symbol.
  * `cas_hook: Option<...>` — Optional function pointer for delegating heavy symbolic commands (`expand`, `factor`, `solve`).

* **`EvalSettings`**
  * `angle: AngleMode` — `AngleMode::Rad` (default), `AngleMode::Deg`, or `AngleMode::Grad`.
  * `complex: ComplexFormat` — `ComplexFormat::Cartesian` ($a + bi$) or `ComplexFormat::Polar` ($r \cdot e^{i\theta}$).
  * `precision: u8` — Number of significant digits used for approximate formatting.

* **`Scalar`**
  * `Rational(i64, i64)` — Exact reduced fraction.
  * `Float(f64)` — Real floating-point value.
  * `Complex(f64, f64)` — Complex number `(real, imag)`.
  * `Undefined` — Undefined result.

### Exposed Functions

| Function | Signature | Description |
| :--- | :--- | :--- |
| `reset_arena` | `fn(&mut MathContext)` | Resets the AST bump allocator to zero (call between independent calculations). |
| `parse` | `fn(&mut MathContext, &str) -> Result<ExprId, MathErr>` | Parses a mathematical expression string into an AST inside the arena. |
| `simplify` | `fn(&mut MathContext, ExprId) -> Result<ExprId, MathErr>` | Applies algebraic simplification and symbolic differentiation rules. |
| `eval_exact` | `fn(&MathContext, ExprId, &EvalSettings) -> Result<Scalar, MathErr>` | Evaluates the AST while preserving exact fractions whenever possible. |
| `eval_approx` | `fn(&MathContext, ExprId, &EvalSettings) -> Result<Scalar, MathErr>` | Evaluates the AST to a floating-point `Float` or `Complex` scalar. |
| `format_expr` | `fn(&MathContext, ExprId, &mut [u8]) -> usize` | Serializes an AST into a UTF-8 byte buffer and returns the number of bytes written. |
| `format_scalar` | `fn(&Scalar, &EvalSettings, bool, &mut [u8]) -> usize` | Formats a `Scalar` (`exact = true` prefers fractional/symbolic output). |
| `set_var` | `fn(&mut MathContext, &str, Scalar) -> Result<(), MathErr>` | Assigns a scalar value to a variable (`"A"` through `"Z"`). |
| `set_ans` | `fn(&mut MathContext, Scalar)` | Updates the `Ans` register. |
| `eval_cas_raw` | `fn(&mut MathContext, &str, &mut [u8]) -> Result<usize, MathErr>` | Executes a CAS command (`expand(...)`, `factor(...)`, `solve(...)`). |

### Error Codes (`MathErr`)

| Variant | Meaning |
| :--- | :--- |
| `MathErr::Syntax` | Missing parenthesis, unexpected token, or malformed expression. |
| `MathErr::UndefinedSymbol` | Unknown variable or function (also returned when an expression remains symbolic in `x` during `eval_exact`). |
| `MathErr::DomainError` | Division by zero, $\ln(x \le 0)$, $\sqrt{x < 0}$ in real mode, etc. |
| `MathErr::OutOfMemory` | The `Arena` is full (expression too deep or `reset_arena` was omitted). |
| `MathErr::Overflow` | 64-bit integer overflow (`Rational` arithmetic or factorial). |
| `MathErr::InvalidArgCount` | Wrong number of arguments supplied to a built-in function (e.g., `deriv` or `int`). |

---

## 5. Supported Syntax and Functions

* **Operators:** `+`, `-`, `*`, `/`, `^` (power), `!` (factorial), implicit multiplication (`2x`, `2π`, `(a+b)(c+d)`).
* **Constants & Variables:** `π` (or `pi`), `e`, `i` (imaginary unit), `Ans`, variables `A`..`Z`.
* **Trigonometry & Hyperbolic:** `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `sinh`, `cosh`, `tanh`.
* **Logarithms & Roots:** `ln`, `log` (base 10), `logb(b, x)`, `exp`, `√(x)` (or `sqrt(x)`), `root(n, x)`.
* **Complex Numbers:** `abs(z)`, `arg(z)`, `Re(z)`, `Im(z)`, `conj(z)`.
* **Arithmetic & Combinatorics:** `gcd(a, b)`, `lcm(a, b)`, `comb(n, k)`, `perm(n, k)`, `floor(x)`, `ceil(x)`.
* **Calculus & Symbolic Algebra:**
  * `deriv(expr, var)` — Symbolic derivative (e.g., `deriv(x^3, x)` $\rightarrow$ `3*x^2`).
  * `deriv(expr, var, val)` — Numerical derivative evaluated at `val`.
  * `int(expr, var, a, b)` — Definite numerical integration over $[a, b]$.
  * `sum(expr, var, a, b)` and `prod(expr, var, a, b)` — Discrete summation $\Sigma$ and product $\Pi$.
  * `simplify(expr)`, `expand(expr)`, `factor(expr)`, `solve(eq, var)`.

---

## 6. Strict Rules for Contributing to `math/library`

When modifying the internal implementation of `librecalc-math-library`, observe these hardware and ABI constraints:

1. **No `static mut` or mutable static state:** The shared library executes directly in-place (XIP) from read-only external flash (`0x900C_0000`). Any non-empty `.bss` or `.data` section in `librecalc-math.elf` will trigger a `MemoryManagement` fault at runtime.
2. **Preserve `MathTable` field order (`math/src/abi.rs`):** Client apps invoke engine routines via fixed function-pointer offsets. Always append new functions to the end of `MathTable` and rebuild both `librecalc-math.bin` and all client apps together (`make`).
3. **External flash updates:** When flashing real hardware, use `build/librecalc-ext.dfu` so that the kernel (`0x9000_0000`), `graphite-ui` (`0x9008_0000`), `librecalc-math` (`0x900C_0000`), and `apps.bin` (`0x9010_0000`) are updated atomically without touching the STM32H7 internal bootloader (`0x0800_0000`).