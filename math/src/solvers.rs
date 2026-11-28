// SPDX-License-Identifier: GPL-3.0-only
use libm::{acos, cos, fabs, pow, sqrt};
use crate::abi::{MathErr, Scalar};

/// Résolution analytique exacte des polynômes de degré 1, 2 et 3
/// `coeffs` est ordonné des puissances décroissantes : [a, b] pour ax+b, [a, b, c] pour ax²+bx+c, etc.
pub fn solve_polynomial(coeffs: &[f64], out: &mut [Scalar; 3]) -> usize {
    match coeffs.len() {
        2 => {
            let (a, b) = (coeffs[0], coeffs[1]);
            if fabs(a) < 1e-14 { return 0; }
            out[0] = Scalar::Real(-b / a);
            1
        }
        3 => {
            let (a, b, c) = (coeffs[0], coeffs[1], coeffs[2]);
            if fabs(a) < 1e-14 {
                return solve_polynomial(&coeffs[1..], out);
            }
            let delta = b * b - 4.0 * a * c;
            if delta > 1e-13 {
                let sq = sqrt(delta);
                out[0] = Scalar::Real((-b - sq) / (2.0 * a));
                out[1] = Scalar::Real((-b + sq) / (2.0 * a));
                2
            } else if fabs(delta) <= 1e-13 {
                out[0] = Scalar::Real(-b / (2.0 * a));
                1
            } else {
                let re = -b / (2.0 * a);
                let im = sqrt(-delta) / fabs(2.0 * a);
                out[0] = Scalar::Complex(re, -im);
                out[1] = Scalar::Complex(re, im);
                2
            }
        }
        4 => {
            let (a0, b0, c0, d0) = (coeffs[0], coeffs[1], coeffs[2], coeffs[3]);
            if fabs(a0) < 1e-14 {
                return solve_polynomial(&coeffs[1..], out);
            }
            // Normalisation : x^3 + a*x^2 + b*x + c = 0 (Méthode de Cardan / Viète)
            let (a, b, c) = (b0 / a0, c0 / a0, d0 / a0);
            let p = b - a * a / 3.0;
            let q = 2.0 * a * a * a / 27.0 - a * b / 3.0 + c;
            let disc = (q * q) / 4.0 + (p * p * p) / 27.0;
            let shift = -a / 3.0;

            if disc > 1e-13 {
                let sq = sqrt(disc);
                let u = cbrt_signed(-q / 2.0 + sq);
                let v = cbrt_signed(-q / 2.0 - sq);
                let r1 = u + v + shift;
                let re = -0.5 * (u + v) + shift;
                let im = (sqrt(3.0) / 2.0) * fabs(u - v);
                out[0] = Scalar::Real(r1);
                out[1] = Scalar::Complex(re, -im);
                out[2] = Scalar::Complex(re, im);
                3
            } else if fabs(disc) <= 1e-13 {
                if fabs(q) < 1e-13 {
                    out[0] = Scalar::Real(shift);
                    1
                } else {
                    let u = cbrt_signed(-q / 2.0);
                    out[0] = Scalar::Real(2.0 * u + shift);
                    out[1] = Scalar::Real(-u + shift);
                    2
                }
            } else {
                // 3 racines réelles distinctes (cas irréductible)
                let r = sqrt(-p / 3.0);
                let phi = acos((-q / 2.0) / (r * r * r));
                let tau = 2.0 * core::f64::consts::PI;
                out[0] = Scalar::Real(2.0 * r * cos(phi / 3.0) + shift);
                out[1] = Scalar::Real(2.0 * r * cos((phi + tau) / 3.0) + shift);
                out[2] = Scalar::Real(2.0 * r * cos((phi + 2.0 * tau) / 3.0) + shift);
                3
            }
        }
        _ => 0,
    }
}

fn cbrt_signed(x: f64) -> f64 {
    if x >= 0.0 { pow(x, 1.0 / 3.0) } else { -pow(-x, 1.0 / 3.0) }
}

/// Résolution de système linéaire AX = B via matrice augmentée (pivot partiel de Gauss)
pub fn solve_linear_system(rows: u8, cols: u8, aug: &[f64], sol_out: &mut [f64; 8]) -> Result<u8, MathErr> {
    let r = rows as usize;
    let c = cols as usize;
    if r == 0 || c != r + 1 || r > 8 || aug.len() < r * c {
        return Err(MathErr::DimensionMismatch);
    }
    let mut m = [0.0f64; 8 * 9];
    m[..r * c].copy_from_slice(&aug[..r * c]);

    for k in 0..r {
        // Recherche du pivot maximal
        let mut max_row = k;
        let mut max_val = fabs(m[k * c + k]);
        for i in (k + 1)..r {
            let v = fabs(m[i * c + k]);
            if v > max_val {
                max_val = v;
                max_row = i;
            }
        }
        if max_val < 1e-12 {
            return Err(MathErr::SingularMatrix);
        }
        if max_row != k {
            for j in k..c {
                m.swap(k * c + j, max_row * c + j);
            }
        }
        let pivot = m[k * c + k];
        for i in (k + 1)..r {
            let factor = m[i * c + k] / pivot;
            for j in k..c {
                m[i * c + j] -= factor * m[k * c + j];
            }
        }
    }

    // Substitution arrière
    for i in (0..r).rev() {
        let mut sum = m[i * c + r];
        for j in (i + 1)..r {
            sum -= m[i * c + j] * sol_out[j];
        }
        sol_out[i] = sum / m[i * c + i];
    }
    Ok(rows)
}
