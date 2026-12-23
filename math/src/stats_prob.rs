// SPDX-License-Identifier: GPL-3.0-only
extern crate alloc;
use crate::abi::{MathErr, RegKind, RegResult, Stats1D};
use alloc::vec::Vec;
use libm::{erf, exp, fabs, lgamma, log, pow, sqrt};

pub fn compute_stats_1d(xs: &[f64], weights: &[f64]) -> Stats1D {
    if xs.is_empty() {
        return Stats1D::default();
    }
    let mut pairs: Vec<(f64, f64)> = xs
        .iter()
        .enumerate()
        .map(|(i, &x)| (x, weights.get(i).copied().unwrap_or(1.0)))
        .filter(|(x, w)| x.is_finite() && w.is_finite() && *w > 0.0)
        .collect();

    if pairs.is_empty() {
        return Stats1D::default();
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut count = 0.0;
    let mut mean = 0.0;
    let mut moment = 0.0;
    let mut sum = 0.0;
    let mut sum_sq = 0.0;
    for &(x, w) in &pairs {
        let next_count = count + w;
        let delta = x - mean;
        mean += delta * w / next_count;
        moment += w * delta * (x - mean);
        count = next_count;
        sum += x * w;
        sum_sq += x * x * w;
    }
    let var = (moment / count).max(0.0);
    let std_dev = sqrt(var);
    let sample_std_dev = if count > 1.0 {
        sqrt(var * count / (count - 1.0))
    } else {
        0.0
    };

    let quantile = |p: f64| -> f64 {
        let target = p * count;
        let mut acc = 0.0;
        for (idx, &(x, w)) in pairs.iter().enumerate() {
            acc += w;
            if acc >= target {
                if fabs(acc - target) < 1e-9 && idx + 1 < pairs.len() {
                    return 0.5 * (x + pairs[idx + 1].0);
                }
                return x;
            }
        }
        pairs.last().unwrap().0
    };

    Stats1D {
        count,
        mean,
        std_dev,
        sample_std_dev,
        min: pairs.first().unwrap().0,
        q1: quantile(0.25),
        median: quantile(0.5),
        q3: quantile(0.75),
        max: pairs.last().unwrap().0,
        sum,
        sum_sq,
    }
}

pub fn compute_regression(xs: &[f64], ys: &[f64], kind: RegKind) -> Result<RegResult, MathErr> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return Err(MathErr::DimensionMismatch);
    }
    if xs[..n]
        .iter()
        .chain(&ys[..n])
        .any(|value| !value.is_finite())
    {
        return Err(MathErr::DomainError);
    }
    let mut res = RegResult::default();

    match kind {
        RegKind::Linear => {
            let nf = n as f64;
            let mean_x = xs[..n].iter().sum::<f64>() / nf;
            let mean_y = ys[..n].iter().sum::<f64>() / nf;
            let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
            for i in 0..n {
                let dx = xs[i] - mean_x;
                let dy = ys[i] - mean_y;
                sxx += dx * dx;
                sxy += dx * dy;
                syy += dy * dy;
            }
            if sxx == 0.0 {
                return Err(MathErr::SingularMatrix);
            }
            let a = sxy / sxx;
            let b = mean_y - a * mean_x;
            let r_den = sqrt(sxx * syy);
            res.coeffs[0] = a;
            res.coeffs[1] = b;
            res.r2 = if r_den > 0.0 {
                let r = sxy / r_den;
                r * r
            } else {
                1.0
            };
        }
        RegKind::Proportional => {
            let (mut sxx, mut sxy, mut syy) = (0.0, 0.0, 0.0);
            for i in 0..n {
                sxx += xs[i] * xs[i];
                sxy += xs[i] * ys[i];
                syy += ys[i] * ys[i];
            }
            if fabs(sxx) < 1e-14 {
                return Err(MathErr::SingularMatrix);
            }
            res.coeffs[0] = sxy / sxx;
            res.r2 = if syy > 0.0 {
                (sxy * sxy) / (sxx * syy)
            } else {
                1.0
            };
        }
        RegKind::Logarithmic => {
            let mut lxs = Vec::with_capacity(n);
            for &x in &xs[..n] {
                if x <= 0.0 {
                    return Err(MathErr::DomainError);
                }
                lxs.push(log(x));
            }
            let lin = compute_regression(&lxs, &ys[..n], RegKind::Linear)?;
            res.coeffs[0] = lin.coeffs[1]; // a + b*ln(x)
            res.coeffs[1] = lin.coeffs[0];
            res.r2 = lin.r2;
        }
        RegKind::Exponential => {
            let mut lys = Vec::with_capacity(n);
            for &y in &ys[..n] {
                if y <= 0.0 {
                    return Err(MathErr::DomainError);
                }
                lys.push(log(y));
            }
            let lin = compute_regression(&xs[..n], &lys, RegKind::Linear)?;
            res.coeffs[0] = exp(lin.coeffs[1]); // a * b^x
            res.coeffs[1] = exp(lin.coeffs[0]);
            res.r2 = lin.r2;
        }
        RegKind::Power => {
            let (mut lxs, mut lys) = (Vec::with_capacity(n), Vec::with_capacity(n));
            for i in 0..n {
                if xs[i] <= 0.0 || ys[i] <= 0.0 {
                    return Err(MathErr::DomainError);
                }
                lxs.push(log(xs[i]));
                lys.push(log(ys[i]));
            }
            let lin = compute_regression(&lxs, &lys, RegKind::Linear)?;
            res.coeffs[0] = exp(lin.coeffs[1]); // a * x^b
            res.coeffs[1] = lin.coeffs[0];
            res.r2 = lin.r2;
        }
        RegKind::Quadratic | RegKind::Cubic => {
            let deg = if kind == RegKind::Quadratic { 2 } else { 3 };
            let m_size = deg + 1;
            let mut aug = [0.0f64; 8 * 9];
            let cols = m_size + 1;
            for r in 0..m_size {
                for c in 0..m_size {
                    let p = (2 * deg - r - c) as i32;
                    aug[r * cols + c] = xs[..n].iter().map(|&x| pow(x, p as f64)).sum();
                }
                let py = (deg - r) as i32;
                aug[r * cols + m_size] = (0..n).map(|i| ys[i] * pow(xs[i], py as f64)).sum();
            }
            let mut sol = [0.0f64; 8];
            crate::solvers::solve_linear_system(m_size as u8, cols as u8, &aug, &mut sol)?;
            res.coeffs[..m_size].copy_from_slice(&sol[..m_size]);

            let mean_y: f64 = ys[..n].iter().sum::<f64>() / (n as f64);
            let ss_tot: f64 = ys[..n]
                .iter()
                .map(|&y| {
                    let d = y - mean_y;
                    d * d
                })
                .sum();
            let ss_res: f64 = (0..n)
                .map(|i| {
                    let mut pred = 0.0;
                    for k in 0..m_size {
                        pred = pred * xs[i] + res.coeffs[k];
                    }
                    let d = ys[i] - pred;
                    d * d
                })
                .sum();
            res.r2 = if ss_tot > 0.0 {
                1.0 - ss_res / ss_tot
            } else {
                1.0
            };
        }
    }
    Ok(res)
}

// --- Lois de probabilités ---

pub fn normal_pdf(x: f64, mu: f64, sigma: f64) -> f64 {
    if x.is_nan() || !mu.is_finite() || !sigma.is_finite() || sigma <= 0.0 {
        return f64::NAN;
    }
    let z = (x - mu) / sigma;
    exp(-0.5 * z * z) / (sigma * sqrt(2.0 * core::f64::consts::PI))
}

pub fn normal_cdf(x: f64, mu: f64, sigma: f64) -> f64 {
    if x.is_nan() || !mu.is_finite() || !sigma.is_finite() || sigma <= 0.0 {
        return f64::NAN;
    }
    0.5 * (1.0 + erf((x - mu) / (sigma * sqrt(2.0))))
}

/// Approximation d'Acklam (précision ~1e-9 sur tout ]0, 1[)
pub fn normal_inv(p: f64, mu: f64, sigma: f64) -> f64 {
    if !(0.0..=1.0).contains(&p) || !mu.is_finite() || !sigma.is_finite() || sigma <= 0.0 {
        return f64::NAN;
    }
    if p == 0.0 {
        return f64::NEG_INFINITY;
    }
    if p == 1.0 {
        return f64::INFINITY;
    }

    const A: [f64; 6] = [
        -3.969683028665376e+01,
        2.209460984245205e+02,
        -2.759285104469687e+02,
        1.383577518672690e+02,
        -3.066479806614716e+01,
        2.506628277459239e+00,
    ];
    const B: [f64; 5] = [
        -5.447609879822406e+01,
        1.615858368580409e+02,
        -1.556989798598866e+02,
        6.680131188771972e+01,
        -1.328068155288572e+01,
    ];
    const C: [f64; 6] = [
        -7.784894002430293e-03,
        -3.223964580411365e-01,
        -2.400758277161838e+00,
        -2.549732539343734e+00,
        4.374664141464968e+00,
        2.938163982698783e+00,
    ];
    const D: [f64; 4] = [
        7.784695709041462e-03,
        3.224671290700398e-01,
        2.445134137142996e+00,
        3.754408661907416e+00,
    ];

    let p_low = 0.02425;
    let z = if p < p_low {
        let q = sqrt(-2.0 * log(p));
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= 1.0 - p_low {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = sqrt(-2.0 * log(1.0 - p));
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };
    mu + sigma * z
}

pub fn binomial_pmf(k: u32, n: u32, p: f64) -> f64 {
    if !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if k > n {
        return 0.0;
    }
    if p == 0.0 {
        return if k == 0 { 1.0 } else { 0.0 };
    }
    if p == 1.0 {
        return if k == n { 1.0 } else { 0.0 };
    }
    let ln_c = lgamma((n + 1) as f64) - lgamma((k + 1) as f64) - lgamma((n - k + 1) as f64);
    exp(ln_c + (k as f64) * log(p) + ((n - k) as f64) * log(1.0 - p))
}

pub fn binomial_cdf(k: u32, n: u32, p: f64) -> f64 {
    if !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if k >= n {
        return 1.0;
    }
    if n > 100_000 {
        let mean = n as f64 * p;
        let deviation = sqrt(n as f64 * p * (1.0 - p));
        if deviation == 0.0 {
            return if k as f64 >= mean { 1.0 } else { 0.0 };
        }
        return normal_cdf(k as f64 + 0.5, mean, deviation);
    }
    (0..=k.min(n)).map(|i| binomial_pmf(i, n, p)).sum()
}

pub fn poisson_pmf(k: u32, lambda: f64) -> f64 {
    if !lambda.is_finite() || lambda < 0.0 {
        return f64::NAN;
    }
    if lambda == 0.0 {
        return if k == 0 { 1.0 } else { 0.0 };
    }
    exp((k as f64) * log(lambda) - lambda - lgamma((k + 1) as f64))
}

pub fn poisson_cdf(k: u32, lambda: f64) -> f64 {
    if !lambda.is_finite() || lambda < 0.0 {
        return f64::NAN;
    }
    if lambda == 0.0 {
        return 1.0;
    }
    if k as f64 > lambda + 12.0 * sqrt(lambda) + 10.0 {
        return 1.0;
    }
    if lambda > 100_000.0 {
        return normal_cdf(k as f64 + 0.5, lambda, sqrt(lambda));
    }
    (0..=k).map(|i| poisson_pmf(i, lambda)).sum()
}

/// Intégration de la densité de Student t (Simpson composite)
pub fn student_cdf(t: f64, df: f64) -> f64 {
    if df <= 0.0 {
        return f64::NAN;
    }
    if t == 0.0 {
        return 0.5;
    }
    let c = exp(lgamma(0.5 * (df + 1.0)) - lgamma(0.5 * df)) / sqrt(df * core::f64::consts::PI);
    let pdf = |x: f64| c * pow(1.0 + (x * x) / df, -0.5 * (df + 1.0));
    0.5 + crate::calculus::integrate_fn(0.0, t, pdf)
}

/// Intégration de la densité du Chi-2
pub fn chi2_cdf(x: f64, df: f64) -> f64 {
    if x <= 0.0 || df <= 0.0 {
        return 0.0;
    }
    let half_k = 0.5 * df;
    let c = 1.0 / (pow(2.0, half_k) * exp(lgamma(half_k)));
    let pdf = |t: f64| {
        if t <= 0.0 {
            0.0
        } else {
            c * pow(t, half_k - 1.0) * exp(-0.5 * t)
        }
    };
    crate::calculus::integrate_fn(0.0, x, pdf)
}
