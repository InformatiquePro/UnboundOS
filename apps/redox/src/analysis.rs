use alloc::{string::String, vec, vec::Vec};

use crate::{
    balance::balance_equation,
    equation::parse_equation,
    error::AnalysisError,
    half_reaction::balance_pair,
    model::{AnalysisResult, Species},
};

pub fn analyze_equation(input: &str) -> Result<AnalysisResult, AnalysisError> {
    let equation = parse_equation(input)?;
    let balanced_equation = balance_equation(&equation);
    let (lhs, rhs, spectators) = remove_spectators(equation.lhs, equation.rhs);
    let active_lhs: Vec<Species> = lhs.into_iter().filter(|item| !is_medium(item)).collect();
    let active_rhs: Vec<Species> = rhs.into_iter().filter(|item| !is_medium(item)).collect();
    let pairs = find_pairs(&active_lhs, &active_rhs);

    if balanced_equation.is_none() && pairs.is_empty() {
        return Err(AnalysisError::NoResult);
    }
    Ok(AnalysisResult {
        balanced_equation,
        pairs,
        spectators,
    })
}

fn remove_spectators(
    mut lhs: Vec<Species>,
    mut rhs: Vec<Species>,
) -> (Vec<Species>, Vec<Species>, Vec<String>) {
    let mut spectators = Vec::new();
    let mut left = 0;
    while left < lhs.len() {
        if let Some(right) = rhs.iter().position(|item| item.same_identity(&lhs[left])) {
            spectators.push(lhs[left].formula.clone());
            lhs.remove(left);
            rhs.remove(right);
        } else {
            left += 1;
        }
    }
    (lhs, rhs, spectators)
}

fn find_pairs(lhs: &[Species], rhs: &[Species]) -> Vec<crate::model::HalfEquation> {
    let mut pairs = Vec::new();
    let mut used_rhs = vec![false; rhs.len()];
    for left in lhs {
        for (index, right) in rhs.iter().enumerate() {
            if used_rhs[index] {
                continue;
            }
            if let Some(pair) = balance_pair(left, right) {
                used_rhs[index] = true;
                pairs.push(pair);
                break;
            }
        }
    }
    pairs
}

fn is_medium(species: &Species) -> bool {
    let hydrogen = species.atom_count("H");
    let oxygen = species.atom_count("O");
    let only_hydrogen_oxygen = species
        .atoms
        .iter()
        .all(|(element, _)| element == "H" || element == "O");
    only_hydrogen_oxygen
        && matches!(
            (hydrogen, oxygen, species.charge),
            (1, 0, 1) | (2, 1, 0) | (1, 1, -1) | (3, 1, 1)
        )
}
