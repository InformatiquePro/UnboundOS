use alloc::{string::String, vec::Vec};

use crate::{elements::is_element_symbol, error::AnalysisError, model::Species};

pub fn parse_species(raw: &str) -> Result<Species, AnalysisError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AnalysisError::EmptySpecies);
    }
    let body = strip_coefficient(trimmed)?;
    let (core, state) = strip_state(body);
    let (formula, charge) = extract_charge(core)?;

    if formula == "e" && charge == -1 {
        return Ok(Species {
            formula: String::from("e-"),
            atoms: Vec::new(),
            charge,
        });
    }

    let mut atoms = parse_atoms(formula)?;
    if atoms.is_empty() {
        return Err(AnalysisError::InvalidFormula);
    }
    atoms.sort_by(|left, right| left.0.cmp(&right.0));

    let mut display = String::from(core);
    display.push_str(state);
    Ok(Species {
        formula: display,
        atoms,
        charge,
    })
}

fn strip_coefficient(input: &str) -> Result<&str, AnalysisError> {
    let digit_count = input.bytes().take_while(u8::is_ascii_digit).count();
    if digit_count == 0 {
        return Ok(input);
    }
    let coefficient = input[..digit_count]
        .parse::<u32>()
        .map_err(|_| AnalysisError::NumberTooLarge)?;
    if coefficient == 0 {
        return Err(AnalysisError::InvalidCoefficient);
    }
    let body = input[digit_count..].trim_start();
    if body.is_empty() {
        Err(AnalysisError::EmptySpecies)
    } else {
        Ok(body)
    }
}

fn strip_state(input: &str) -> (&str, &str) {
    for suffix in ["(aq)", "(s)", "(l)", "(g)"] {
        if input.len() >= suffix.len()
            && input[input.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
        {
            let split = input.len() - suffix.len();
            return (input[..split].trim_end(), &input[split..]);
        }
    }
    (input, "")
}

fn extract_charge(input: &str) -> Result<(&str, i32), AnalysisError> {
    let bytes = input.as_bytes();
    let Some(&last) = bytes.last() else {
        return Err(AnalysisError::InvalidFormula);
    };
    let sign = match last {
        b'+' => 1,
        b'-' => -1,
        _ => {
            return if input.contains('^') {
                Err(AnalysisError::InvalidCharge)
            } else {
                Ok((input, 0))
            };
        }
    };

    let charge_end = input.len() - 1;
    if let Some(caret) = input[..charge_end].rfind('^') {
        let magnitude_text = &input[caret + 1..charge_end];
        let magnitude = if magnitude_text.is_empty() {
            1
        } else {
            magnitude_text
                .parse::<i32>()
                .map_err(|_| AnalysisError::InvalidCharge)?
        };
        if caret == 0 || magnitude == 0 {
            return Err(AnalysisError::InvalidCharge);
        }
        return Ok((&input[..caret], sign * magnitude));
    }

    let digit_start = input[..charge_end]
        .bytes()
        .rposition(|byte| !byte.is_ascii_digit())
        .map_or(0, |position| position + 1);
    let digits = &input[digit_start..charge_end];
    let atom_prefix = &input[..digit_start];
    if !digits.is_empty()
        && atom_prefix.ends_with(|character: char| character.is_ascii_lowercase())
        && is_element_symbol(atom_prefix)
    {
        let magnitude = digits
            .parse::<i32>()
            .map_err(|_| AnalysisError::InvalidCharge)?;
        if magnitude == 0 {
            return Err(AnalysisError::InvalidCharge);
        }
        Ok((atom_prefix, sign * magnitude))
    } else {
        Ok((&input[..charge_end], sign))
    }
}

fn parse_atoms(formula: &str) -> Result<Vec<(String, u32)>, AnalysisError> {
    let mut atoms = Vec::new();
    for (index, part) in formula.split('.').enumerate() {
        if part.is_empty() {
            return Err(AnalysisError::InvalidFormula);
        }
        let digit_count = part.bytes().take_while(u8::is_ascii_digit).count();
        let (multiplier, body) = if digit_count > 0 {
            if index == 0 {
                return Err(AnalysisError::InvalidFormula);
            }
            let multiplier = part[..digit_count]
                .parse::<u32>()
                .map_err(|_| AnalysisError::NumberTooLarge)?;
            if multiplier == 0 {
                return Err(AnalysisError::InvalidFormula);
            }
            (multiplier, &part[digit_count..])
        } else {
            (1, part)
        };
        let bytes = body.as_bytes();
        let (part_atoms, position) = parse_group(bytes, 0, None)?;
        if position != bytes.len() || part_atoms.is_empty() {
            return Err(AnalysisError::UnexpectedGroupEnd);
        }
        for (symbol, count) in part_atoms {
            add_atom(&mut atoms, &symbol, checked_product(count, multiplier)?)?;
        }
    }
    Ok(atoms)
}

fn parse_group(
    bytes: &[u8],
    mut position: usize,
    closing: Option<u8>,
) -> Result<(Vec<(String, u32)>, usize), AnalysisError> {
    let mut atoms = Vec::new();
    while position < bytes.len() {
        if Some(bytes[position]) == closing {
            return Ok((atoms, position + 1));
        }
        match bytes[position] {
            b'(' | b'[' => {
                let expected = if bytes[position] == b'(' { b')' } else { b']' };
                let (inner, next) = parse_group(bytes, position + 1, Some(expected))?;
                if inner.is_empty() {
                    return Err(AnalysisError::InvalidFormula);
                }
                position = next;
                let (multiplier, next) = parse_count(bytes, position)?;
                position = next;
                for (symbol, count) in inner {
                    add_atom(&mut atoms, &symbol, checked_product(count, multiplier)?)?;
                }
            }
            b')' | b']' => return Err(AnalysisError::UnexpectedGroupEnd),
            byte if byte.is_ascii_uppercase() => {
                let start = position;
                position += 1;
                while position < bytes.len() && bytes[position].is_ascii_lowercase() {
                    position += 1;
                }
                let symbol = core::str::from_utf8(&bytes[start..position])
                    .map_err(|_| AnalysisError::InvalidFormula)?;
                if !is_element_symbol(symbol) {
                    return Err(AnalysisError::UnknownElement);
                }
                let (count, next) = parse_count(bytes, position)?;
                position = next;
                add_atom(&mut atoms, symbol, count)?;
            }
            _ => return Err(AnalysisError::InvalidFormula),
        }
    }
    if closing.is_some() {
        Err(AnalysisError::UnclosedGroup)
    } else {
        Ok((atoms, position))
    }
}

fn parse_count(bytes: &[u8], mut position: usize) -> Result<(u32, usize), AnalysisError> {
    let start = position;
    let mut count = 0u32;
    while position < bytes.len() && bytes[position].is_ascii_digit() {
        count = count
            .checked_mul(10)
            .and_then(|value| value.checked_add(u32::from(bytes[position] - b'0')))
            .ok_or(AnalysisError::NumberTooLarge)?;
        position += 1;
    }
    if position > start && count == 0 {
        Err(AnalysisError::InvalidFormula)
    } else {
        Ok((count.max(1), position))
    }
}

fn checked_product(left: u32, right: u32) -> Result<u32, AnalysisError> {
    left.checked_mul(right).ok_or(AnalysisError::NumberTooLarge)
}

fn add_atom(atoms: &mut Vec<(String, u32)>, symbol: &str, count: u32) -> Result<(), AnalysisError> {
    if let Some((_, current)) = atoms.iter_mut().find(|(item, _)| item == symbol) {
        *current = current
            .checked_add(count)
            .ok_or(AnalysisError::NumberTooLarge)?;
    } else {
        atoms.push((String::from(symbol), count));
    }
    Ok(())
}
