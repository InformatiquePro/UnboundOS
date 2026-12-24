// SPDX-License-Identifier: GPL-3.0-only

//! Exact helpers shared by domain applications.

use alloc::vec::Vec;

const MAX_COLUMNS: usize = 16;
const MAX_FREE_COLUMNS: usize = 4;

#[derive(Clone, Copy)]
struct Fraction {
    numerator: i64,
    denominator: i64,
}

impl Fraction {
    const ZERO: Self = Self {
        numerator: 0,
        denominator: 1,
    };

    const fn integer(value: i64) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    fn new(mut numerator: i64, mut denominator: i64) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        if denominator < 0 {
            numerator = numerator.checked_neg()?;
            denominator = denominator.checked_neg()?;
        }
        if numerator == 0 {
            return Some(Self::ZERO);
        }
        let divisor = i64::try_from(gcd(numerator.unsigned_abs(), denominator as u64)).ok()?;
        Some(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    fn subtract(self, other: Self) -> Option<Self> {
        Self::new(
            self.numerator
                .checked_mul(other.denominator)?
                .checked_sub(other.numerator.checked_mul(self.denominator)?)?,
            self.denominator.checked_mul(other.denominator)?,
        )
    }

    fn multiply(self, other: Self) -> Option<Self> {
        Self::new(
            self.numerator.checked_mul(other.numerator)?,
            self.denominator.checked_mul(other.denominator)?,
        )
    }

    fn divide(self, other: Self) -> Option<Self> {
        Self::new(
            self.numerator.checked_mul(other.denominator)?,
            self.denominator.checked_mul(other.numerator)?,
        )
    }
}

/// Finds a smallest strictly-positive integer vector `x` such that `A*x = 0`.
///
/// `matrix` is row-major. On success, the function writes `cols` normalized
/// coefficients and returns `cols`; it returns zero for invalid dimensions,
/// arithmetic overflow, or when no supported positive solution exists.
pub fn solve_positive_integer_nullspace(
    rows: u8,
    cols: u8,
    matrix: &[i64],
    output: &mut [i64],
) -> usize {
    let rows = usize::from(rows);
    let columns = usize::from(cols);
    if rows == 0
        || columns < 2
        || columns > MAX_COLUMNS
        || output.len() < columns
        || rows.checked_mul(columns) != Some(matrix.len())
    {
        return 0;
    }

    let mut reduced: Vec<Fraction> = matrix.iter().copied().map(Fraction::integer).collect();
    let Some((pivots, pivot_count)) = reduce(&mut reduced, rows, columns) else {
        return 0;
    };
    let mut free = [0usize; MAX_FREE_COLUMNS];
    let mut free_count = 0;
    for column in 0..columns {
        if !pivots[..pivot_count].contains(&column) {
            if free_count == MAX_FREE_COLUMNS {
                return 0;
            }
            free[free_count] = column;
            free_count += 1;
        }
    }
    if free_count == 0 {
        return 0;
    }

    let maximum = [0, 1, 12, 8, 5][free_count];
    let mut assignments = [1i64; MAX_FREE_COLUMNS];
    let mut best = [0i64; MAX_COLUMNS];
    let mut found = false;
    search(
        0,
        maximum,
        &mut assignments,
        &reduced,
        columns,
        &pivots[..pivot_count],
        &free[..free_count],
        &mut best,
        &mut found,
    );
    if !found {
        return 0;
    }
    output[..columns].copy_from_slice(&best[..columns]);
    columns
}

fn reduce(
    matrix: &mut [Fraction],
    rows: usize,
    columns: usize,
) -> Option<([usize; MAX_COLUMNS], usize)> {
    let mut pivots = [0usize; MAX_COLUMNS];
    let mut pivot_count = 0;
    for column in 0..columns {
        if pivot_count == rows {
            break;
        }
        let Some(selected) =
            (pivot_count..rows).find(|&row| matrix[row * columns + column].numerator != 0)
        else {
            continue;
        };
        for current in 0..columns {
            matrix.swap(
                pivot_count * columns + current,
                selected * columns + current,
            );
        }
        let pivot = matrix[pivot_count * columns + column];
        for current in column..columns {
            let index = pivot_count * columns + current;
            matrix[index] = matrix[index].divide(pivot)?;
        }
        for row in 0..rows {
            let factor = matrix[row * columns + column];
            if row == pivot_count || factor.numerator == 0 {
                continue;
            }
            for current in column..columns {
                let index = row * columns + current;
                let pivot_value = matrix[pivot_count * columns + current];
                matrix[index] = matrix[index].subtract(factor.multiply(pivot_value)?)?;
            }
        }
        pivots[pivot_count] = column;
        pivot_count += 1;
    }
    Some((pivots, pivot_count))
}

#[allow(clippy::too_many_arguments)]
fn search(
    depth: usize,
    maximum: i64,
    assignments: &mut [i64; MAX_FREE_COLUMNS],
    matrix: &[Fraction],
    columns: usize,
    pivots: &[usize],
    free: &[usize],
    best: &mut [i64; MAX_COLUMNS],
    found: &mut bool,
) {
    if depth == free.len() {
        if let Some(candidate) = candidate(matrix, columns, pivots, free, assignments) {
            if !*found || is_better(&candidate[..columns], &best[..columns]) {
                best[..columns].copy_from_slice(&candidate[..columns]);
                *found = true;
            }
        }
        return;
    }
    for value in 1..=maximum {
        assignments[depth] = value;
        search(
            depth + 1,
            maximum,
            assignments,
            matrix,
            columns,
            pivots,
            free,
            best,
            found,
        );
    }
}

fn candidate(
    matrix: &[Fraction],
    columns: usize,
    pivots: &[usize],
    free: &[usize],
    assignments: &[i64],
) -> Option<[i64; MAX_COLUMNS]> {
    let mut solution = [Fraction::ZERO; MAX_COLUMNS];
    for (&column, &value) in free.iter().zip(assignments) {
        solution[column] = Fraction::integer(value);
    }
    for (row, &pivot) in pivots.iter().enumerate() {
        let mut value = Fraction::ZERO;
        for &column in free {
            value = value.subtract(matrix[row * columns + column].multiply(solution[column])?)?;
        }
        solution[pivot] = value;
    }
    if solution[..columns].iter().any(|value| value.numerator <= 0) {
        return None;
    }

    let mut denominator = 1i64;
    for value in &solution[..columns] {
        denominator = checked_lcm(denominator, value.denominator)?;
    }
    let mut integers = [0i64; MAX_COLUMNS];
    for (output, value) in integers.iter_mut().zip(&solution[..columns]) {
        *output = value
            .numerator
            .checked_mul(denominator / value.denominator)?;
    }
    let mut divisor = 0u64;
    for value in &integers[..columns] {
        divisor = gcd(divisor, value.unsigned_abs());
    }
    let divisor = i64::try_from(divisor).ok()?;
    for value in &mut integers[..columns] {
        *value /= divisor;
    }
    Some(integers)
}

fn is_better(candidate: &[i64], current: &[i64]) -> bool {
    let candidate_sum = candidate
        .iter()
        .try_fold(0i64, |sum, value| sum.checked_add(*value));
    let current_sum = current
        .iter()
        .try_fold(0i64, |sum, value| sum.checked_add(*value));
    match (candidate_sum, current_sum) {
        (Some(candidate_sum), Some(current_sum)) => {
            let candidate_score = (candidate_sum, candidate.iter().max());
            let current_score = (current_sum, current.iter().max());
            candidate_score < current_score
                || (candidate_score == current_score && candidate < current)
        }
        (Some(_), None) => true,
        _ => false,
    }
}

fn gcd(mut left: u64, mut right: u64) -> u64 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left
}

fn checked_lcm(left: i64, right: i64) -> Option<i64> {
    let divisor = i64::try_from(gcd(left.unsigned_abs(), right.unsigned_abs())).ok()?;
    left.checked_div(divisor)?.checked_mul(right)?.checked_abs()
}
