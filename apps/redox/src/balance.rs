use alloc::{format, string::String, vec, vec::Vec};

use crate::{
    math_bridge::solve_positive_integer_nullspace,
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
    let columns = lhs_len.checked_add(equation.rhs.len())?;
    if columns < 2 {
        return None;
    }
    let elements = collect_elements(equation);
    let rows = elements.len().checked_add(1)?;
    let mut matrix = vec![0i64; rows.checked_mul(columns)?];

    for (row, element) in elements.iter().enumerate() {
        let row = &mut matrix[row * columns..(row + 1) * columns];
        fill_atom_row(row, &equation.lhs, 0, element, 1);
        fill_atom_row(row, &equation.rhs, lhs_len, element, -1);
    }
    let charge_row = elements.len() * columns;
    for (column, species) in equation.lhs.iter().enumerate() {
        matrix[charge_row + column] = i64::from(species.charge);
    }
    for (offset, species) in equation.rhs.iter().enumerate() {
        matrix[charge_row + lhs_len + offset] = -i64::from(species.charge);
    }

    let mut coefficients = vec![0i64; columns];
    let solved = solve_positive_integer_nullspace(
        u8::try_from(rows).ok()?,
        u8::try_from(columns).ok()?,
        &matrix,
        &mut coefficients,
    );
    (solved == columns).then_some(coefficients)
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

fn fill_atom_row(row: &mut [i64], species: &[Species], offset: usize, element: &str, sign: i64) {
    for (index, item) in species.iter().enumerate() {
        row[offset + index] = sign * i64::from(item.atom_count(element));
    }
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
