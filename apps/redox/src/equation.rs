use alloc::vec::Vec;

use crate::{
    error::AnalysisError,
    formula::parse_species,
    model::{Equation, Species},
    normalize::normalize_input,
};

pub fn parse_equation(input: &str) -> Result<Equation, AnalysisError> {
    let normalized = normalize_input(input);
    let arrows = find_arrows(&normalized);
    let &(position, length) = arrows.first().ok_or(AnalysisError::MissingArrow)?;
    if arrows.len() != 1 {
        return Err(AnalysisError::MultipleArrows);
    }
    let lhs = parse_side(&normalized[..position])?;
    let rhs = parse_side(&normalized[position + length..])?;
    if lhs.is_empty() || rhs.is_empty() {
        return Err(AnalysisError::EmptySide);
    }
    Ok(Equation { lhs, rhs })
}

fn find_arrows(input: &str) -> Vec<(usize, usize)> {
    let bytes = input.as_bytes();
    let mut arrows = Vec::new();
    let mut position = 0;
    while position < bytes.len() {
        if bytes[position] == b'-' && bytes.get(position + 1) == Some(&b'>') {
            arrows.push((position, 2));
            position += 2;
        } else if bytes[position] == b'=' {
            arrows.push((position, 1));
            position += 1;
        } else {
            position += 1;
        }
    }
    arrows
}

fn parse_side(side: &str) -> Result<Vec<Species>, AnalysisError> {
    if side.trim().is_empty() {
        return Err(AnalysisError::EmptySide);
    }
    let bytes = side.as_bytes();
    let mut species = Vec::new();
    let mut start = 0;
    for position in 0..bytes.len() {
        if bytes[position] == b'+' && is_separator(bytes, position) {
            push_species(&mut species, &side[start..position])?;
            start = position + 1;
        }
    }
    push_species(&mut species, &side[start..])?;
    Ok(species)
}

fn is_separator(bytes: &[u8], position: usize) -> bool {
    if position > 0 && bytes[position - 1].is_ascii_whitespace() {
        return true;
    }
    let mut next = position + 1;
    while next < bytes.len() && bytes[next].is_ascii_whitespace() {
        next += 1;
    }
    next < bytes.len() && bytes[next] != b'+' && !starts_with_state(&bytes[next..])
}

fn starts_with_state(bytes: &[u8]) -> bool {
    [
        b"(aq)".as_slice(),
        b"(s)".as_slice(),
        b"(l)".as_slice(),
        b"(g)".as_slice(),
    ]
    .iter()
    .any(|suffix| bytes.len() >= suffix.len() && bytes[..suffix.len()].eq_ignore_ascii_case(suffix))
}

fn push_species(output: &mut Vec<Species>, raw: &str) -> Result<(), AnalysisError> {
    if raw.trim().is_empty() {
        return Err(AnalysisError::EmptySpecies);
    }
    output.push(parse_species(raw)?);
    Ok(())
}
