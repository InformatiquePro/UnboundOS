// SPDX-License-Identifier: GPL-3.0-only
use crate::abi::MathErr;
use libm::fabs;

pub fn mat_mul(
    (r1, c1): (u8, u8),
    a: &[f64],
    (r2, c2): (u8, u8),
    b: &[f64],
    out: &mut [f64; 64],
) -> Result<(u8, u8), MathErr> {
    if c1 != r2 || r1 == 0 || c1 == 0 || r2 == 0 || c2 == 0 || r1 > 8 || c1 > 8 || r2 > 8 || c2 > 8
    {
        return Err(MathErr::DimensionMismatch);
    }
    let (r1u, c1u, c2u) = (r1 as usize, c1 as usize, c2 as usize);
    // Ne pas lire au-dela des tranches fournies par l'appelant.
    if a.len() < r1u * c1u || b.len() < c1u * c2u {
        return Err(MathErr::DimensionMismatch);
    }
    if a[..r1u * c1u].iter().any(|value| !value.is_finite())
        || b[..c1u * c2u].iter().any(|value| !value.is_finite())
    {
        return Err(MathErr::DomainError);
    }
    for i in 0..r1u {
        for j in 0..c2u {
            let mut sum = 0.0;
            for k in 0..c1u {
                sum += a[i * c1u + k] * b[k * c2u + j];
            }
            out[i * c2u + j] = sum;
        }
    }
    Ok((r1, c2))
}

pub fn mat_det(n: u8, a: &[f64]) -> Result<f64, MathErr> {
    let nu = n as usize;
    if nu == 0 || nu > 8 || a.len() < nu * nu {
        return Err(MathErr::DimensionMismatch);
    }
    if a[..nu * nu].iter().any(|value| !value.is_finite()) {
        return Err(MathErr::DomainError);
    }
    let mut m = [0.0f64; 64];
    m[..nu * nu].copy_from_slice(&a[..nu * nu]);
    let mut det = 1.0;

    for k in 0..nu {
        let mut pivot_row = k;
        for i in (k + 1)..nu {
            if fabs(m[i * nu + k]) > fabs(m[pivot_row * nu + k]) {
                pivot_row = i;
            }
        }
        if m[pivot_row * nu + k] == 0.0 {
            return Ok(0.0);
        }
        if pivot_row != k {
            for j in k..nu {
                m.swap(k * nu + j, pivot_row * nu + j);
            }
            det = -det;
        }
        let piv = m[k * nu + k];
        det *= piv;
        for i in (k + 1)..nu {
            let f = m[i * nu + k] / piv;
            for j in k..nu {
                m[i * nu + j] -= f * m[k * nu + j];
            }
        }
    }
    Ok(det)
}

pub fn mat_inv(n: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr> {
    let nu = n as usize;
    if nu == 0 || nu > 8 || a.len() < nu * nu {
        return Err(MathErr::DimensionMismatch);
    }
    if a[..nu * nu].iter().any(|value| !value.is_finite()) {
        return Err(MathErr::DomainError);
    }
    let mut aug = [0.0f64; 8 * 16];
    let w = 2 * nu;
    for i in 0..nu {
        for j in 0..nu {
            aug[i * w + j] = a[i * nu + j];
        }
        aug[i * w + nu + i] = 1.0;
    }

    for k in 0..nu {
        let mut piv_r = k;
        for i in (k + 1)..nu {
            if fabs(aug[i * w + k]) > fabs(aug[piv_r * w + k]) {
                piv_r = i;
            }
        }
        let piv = aug[piv_r * w + k];
        if piv == 0.0 {
            return Err(MathErr::SingularMatrix);
        }
        if piv_r != k {
            for j in 0..w {
                aug.swap(k * w + j, piv_r * w + j);
            }
        }
        for j in 0..w {
            aug[k * w + j] /= piv;
        }
        for i in 0..nu {
            if i != k {
                let f = aug[i * w + k];
                for j in 0..w {
                    aug[i * w + j] -= f * aug[k * w + j];
                }
            }
        }
    }

    for i in 0..nu {
        for j in 0..nu {
            out[i * nu + j] = aug[i * w + nu + j];
        }
    }
    Ok(())
}

pub fn mat_rref(rows: u8, cols: u8, a: &[f64], out: &mut [f64; 64]) -> Result<(), MathErr> {
    let (r, c) = (rows as usize, cols as usize);
    if r == 0 || c == 0 || r > 8 || c > 8 || a.len() < r * c {
        return Err(MathErr::DimensionMismatch);
    }
    if a[..r * c].iter().any(|value| !value.is_finite()) {
        return Err(MathErr::DomainError);
    }
    out[..r * c].copy_from_slice(&a[..r * c]);
    let mut lead = 0usize;

    for row in 0..r {
        if lead >= c {
            break;
        }
        let mut i = row;
        while out[i * c + lead] == 0.0 {
            i += 1;
            if i == r {
                i = row;
                lead += 1;
                if lead == c {
                    return Ok(());
                }
            }
        }
        for j in 0..c {
            out.swap(i * c + j, row * c + j);
        }
        let div = out[row * c + lead];
        for j in 0..c {
            out[row * c + j] /= div;
        }
        for k in 0..r {
            if k != row {
                let mult = out[k * c + lead];
                for j in 0..c {
                    out[k * c + j] -= mult * out[row * c + j];
                }
            }
        }
        lead += 1;
    }
    Ok(())
}
