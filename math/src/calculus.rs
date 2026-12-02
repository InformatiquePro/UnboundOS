// SPDX-License-Identifier: GPL-3.0-only
use libm::fabs;

/// Intégration numérique haute précision (Quadrature de Gauss-Legendre à 16 points composite)
pub fn integrate_fn<F: FnMut(f64) -> f64>(a: f64, b: f64, mut f: F) -> f64 {
    if a == b {
        return 0.0;
    }
    // Abscisses et poids de Gauss-Legendre 8 points (symétriques -> 16 évaluations par sous-intervalle)
    const X: [f64; 8] = [
        0.09501250983763744,
        0.2816035507792589,
        0.45801677765722737,
        0.6178762444026438,
        0.755404408355003,
        0.8656312023878318,
        0.9445750230732326,
        0.9894009349916499,
    ];
    const W: [f64; 8] = [
        0.1894506104550685,
        0.18260341504492358,
        0.16915651939500254,
        0.14959598881657674,
        0.12462897125553388,
        0.09515851168249279,
        0.062253523938647894,
        0.027152459411754096,
    ];

    let panels = 16;
    let step = (b - a) / (panels as f64);
    let mut total = 0.0;

    for p in 0..panels {
        let lo = a + (p as f64) * step;
        let mid = lo + 0.5 * step;
        let half = 0.5 * step;
        let mut sum = 0.0;
        for k in 0..8 {
            let dx = half * X[k];
            sum += W[k] * (f(mid - dx) + f(mid + dx));
        }
        total += sum * half;
    }
    total
}

/// Recherche de racine par méthode de Brent sur [a, b]
pub fn brent_root<F: FnMut(f64) -> f64>(mut a: f64, mut b: f64, mut f: F) -> Option<f64> {
    let mut fa = f(a);
    let mut fb = f(b);
    if fa.is_nan() || fb.is_nan() || fa * fb > 0.0 {
        return None;
    }
    if fabs(fa) < fabs(fb) {
        core::mem::swap(&mut a, &mut b);
        core::mem::swap(&mut fa, &mut fb);
    }
    let mut c = a;
    let mut fc = fa;
    let mut d = b - a;
    let mut e = d;

    for _ in 0..100 {
        if fb == 0.0 || fabs(b - a) < 1e-12 {
            return Some(b);
        }
        if fabs(fc) < fabs(fb) {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol = 2.0 * f64::EPSILON * fabs(b) + 1e-13;
        let m = 0.5 * (c - b);
        if fabs(m) <= tol || fb == 0.0 {
            return Some(b);
        }
        if fabs(e) >= tol && fabs(fa) > fabs(fb) {
            let s = fb / fa;
            let (p, q) = if a == c {
                (2.0 * m * s, 1.0 - s)
            } else {
                let q1 = fa / fc;
                let r = fb / fc;
                (
                    s * (2.0 * m * q1 * (q1 - r) - (b - a) * (r - 1.0)),
                    (q1 - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            let (p, q) = if p > 0.0 { (p, -q) } else { (-p, q) };
            if 2.0 * p < (3.0 * m * q - fabs(tol * q)).min(fabs(e * q)) {
                e = d;
                d = p / q;
            } else {
                d = m;
                e = d;
            }
        } else {
            d = m;
            e = d;
        }
        a = b;
        fa = fb;
        b += if fabs(d) > tol {
            d
        } else if m > 0.0 {
            tol
        } else {
            -tol
        };
        fb = f(b);
        if (fb > 0.0 && fc > 0.0) || (fb < 0.0 && fc < 0.0) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
    }
    Some(b)
}

/// Recherche d'extremum (minimum ou maximum) par section dorée + interpolation parabolique (Brent)
pub fn golden_extremum<F: FnMut(f64) -> f64>(
    mut a: f64,
    mut b: f64,
    find_max: bool,
    mut f: F,
) -> Option<f64> {
    let sign = if find_max { -1.0 } else { 1.0 };
    let phi = 0.6180339887498949;
    let mut x1 = b - phi * (b - a);
    let mut x2 = a + phi * (b - a);
    let mut f1 = sign * f(x1);
    let mut f2 = sign * f(x2);

    for _ in 0..80 {
        if fabs(b - a) < 1e-10 {
            break;
        }
        if f1 < f2 {
            b = x2;
            x2 = x1;
            f2 = f1;
            x1 = b - phi * (b - a);
            f1 = sign * f(x1);
        } else {
            a = x1;
            x1 = x2;
            f1 = f2;
            x2 = a + phi * (b - a);
            f2 = sign * f(x2);
        }
    }
    let mid = 0.5 * (a + b);
    if f(mid).is_nan() {
        None
    } else {
        Some(mid)
    }
}
