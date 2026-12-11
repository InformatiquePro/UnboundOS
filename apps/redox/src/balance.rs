use alloc::{format, string::String, vec, vec::Vec};

use crate::{
    fraction::{Fraction, gcd_i64, lcm_i64},
    model::{Equation, Species},
};

pub fn balance_equation(equation: &Equation) -> Option<String> {
    let coefficients = solve_coefficients(equation)?;
    Some(format!(
        "{} -> {}",
        format_side(&equation.lhs, &coefficients[..equation.lhs.len()]),
        format_side(&equation.rhs, &coefficients[equation.lhs.len()..])
    ))
}

fn solve_coefficients(equation: &Equation) -> Option<Vec<i64>> {
    let lhs_len = equation.lhs.len();
    let columns = lhs_len + equation.rhs.len();
    if columns < 2 {
        return None;
    }
    let elements = collect_elements(equation);
    let rows = elements.len() + 1;
    let mut matrix = vec![vec![Fraction::ZERO; columns]; rows];

    for (row, element) in elements.iter().enumerate() {
        fill_atom_row(&mut matrix[row], &equation.lhs, 0, element, 1);
        fill_atom_row(&mut matrix[row], &equation.rhs, lhs_len, element, -1);
    }
    for (column, species) in equation.lhs.iter().enumerate() {
        matrix[elements.len()][column] = Fraction::from_integer(i64::from(species.charge));
    }
    for (offset, species) in equation.rhs.iter().enumerate() {
        matrix[elements.len()][lhs_len + offset] =
            Fraction::from_integer(-i64::from(species.charge));
    }

    let pivot_columns = reduce(&mut matrix);
    let free_columns: Vec<usize> = (0..columns)
        .filter(|column| !pivot_columns.contains(column))
        .collect();
    if free_columns.is_empty() || free_columns.len() > 4 {
        return None;
    }

    let maximum = match free_columns.len() {
        1 => 1,
        2 => 12,
        3 => 8,
        _ => 5,
    };
    let mut assignments = vec![1i64; free_columns.len()];
    let mut best = None;
    search_assignments(
        0,
        maximum,
        &mut assignments,
        &matrix,
        &pivot_columns,
        &free_columns,
        &mut best,
    );
    best
}

fn collect_elements(equation: &Equation) -> Vec<String> {
    let mut elements = Vec::new();
    for species in equation.lhs.iter().chain(equation.rhs.iter()) {
        for (element, _) in &species.atoms {
            if !elements.contains(element) {
                elements.push(element.clone());
            }
        }
    }
    elements
}

fn fill_atom_row(
    row: &mut [Fraction],
    species: &[Species],
    offset: usize,
    element: &str,
    sign: i64,
) {
    for (index, item) in species.iter().enumerate() {
        row[offset + index] = Fraction::from_integer(sign * i64::from(item.atom_count(element)));
    }
}

fn reduce(matrix: &mut [Vec<Fraction>]) -> Vec<usize> {
    let rows = matrix.len();
    let columns = matrix.first().map_or(0, Vec::len);
    let mut pivot_columns = Vec::new();
    let mut pivot_row = 0;
    for column in 0..columns {
        if pivot_row == rows {
            break;
        }
        let Some(selected) = (pivot_row..rows).find(|&row| matrix[row][column].num != 0) else {
            continue;
        };
        matrix.swap(pivot_row, selected);
        let pivot = matrix[pivot_row][column];
        let mut current = column;
        while current < columns {
            matrix[pivot_row][current] = matrix[pivot_row][current].divide(pivot);
            current += 1;
        }
        for row in 0..rows {
            if row == pivot_row || matrix[row][column].num == 0 {
                continue;
            }
            let factor = matrix[row][column];
            let mut current = column;
            while current < columns {
                let removed = factor.multiply(matrix[pivot_row][current]);
                matrix[row][current] = matrix[row][current].subtract(removed);
                current += 1;
            }
        }
        pivot_columns.push(column);
        pivot_row += 1;
    }
    pivot_columns
}

fn search_assignments(
    depth: usize,
    maximum: i64,
    assignments: &mut [i64],
    matrix: &[Vec<Fraction>],
    pivots: &[usize],
    free: &[usize],
    best: &mut Option<Vec<i64>>,
) {
    if depth == assignments.len() {
        if let Some(candidate) = candidate(matrix, pivots, free, assignments)
            && is_better(&candidate, best.as_deref())
        {
            *best = Some(candidate);
        }
        return;
    }
    for value in 1..=maximum {
        assignments[depth] = value;
        search_assignments(depth + 1, maximum, assignments, matrix, pivots, free, best);
    }
}

fn candidate(
    matrix: &[Vec<Fraction>],
    pivots: &[usize],
    free: &[usize],
    assignments: &[i64],
) -> Option<Vec<i64>> {
    let columns = matrix.first()?.len();
    let mut solution = vec![Fraction::ZERO; columns];
    for (&column, &value) in free.iter().zip(assignments.iter()) {
        solution[column] = Fraction::from_integer(value);
    }
    for (row, &pivot) in pivots.iter().enumerate() {
        let mut value = Fraction::ZERO;
        for &column in free {
            value = value.subtract(matrix[row][column].multiply(solution[column]));
        }
        solution[pivot] = value;
    }
    if solution.iter().any(|value| value.num <= 0) {
        return None;
    }
    let denominator = solution
        .iter()
        .fold(1, |common, value| lcm_i64(common, value.den));
    let mut integers: Vec<i64> = solution
        .iter()
        .map(|value| value.num * (denominator / value.den))
        .collect();
    let divisor = integers.iter().copied().fold(0, |common, value| {
        if common == 0 {
            value
        } else {
            gcd_i64(common, value)
        }
    });
    for value in &mut integers {
        *value /= divisor;
    }
    Some(integers)
}

fn is_better(candidate: &[i64], current: Option<&[i64]>) -> bool {
    let Some(current) = current else { return true };
    let candidate_score = (candidate.iter().sum::<i64>(), candidate.iter().max());
    let current_score = (current.iter().sum::<i64>(), current.iter().max());
    candidate_score < current_score || (candidate_score == current_score && candidate < current)
}

fn format_side(species: &[Species], coefficients: &[i64]) -> String {
    species
        .iter()
        .zip(coefficients)
        .map(|(item, coefficient)| {
            if *coefficient == 1 {
                item.formula.clone()
            } else {
                format!("{} {}", coefficient, item.formula)
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}
