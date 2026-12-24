// SPDX-License-Identifier: GPL-3.0-only

pub fn solve_positive_integer_nullspace(
    rows: u8,
    cols: u8,
    matrix: &[i64],
    output: &mut [i64],
) -> usize {
    librecalc_math::solve_positive_integer_nullspace(rows, cols, matrix, output)
}
