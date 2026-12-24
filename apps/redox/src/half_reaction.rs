use alloc::{format, string::String, vec, vec::Vec};

use crate::model::{HalfEquation, Species};

fn gcd_u32(mut left: u32, mut right: u32) -> u32 {
    while right != 0 {
        let remainder = left % right;
        left = right;
        right = remainder;
    }
    left.max(1)
}

pub fn balance_pair(left: &Species, right: &Species) -> Option<HalfEquation> {
    let key = shared_key(left, right)?;
    if has_unbalanced_extra_elements(left, right, &key) {
        return None;
    }
    let left_count = left.atom_count(&key).max(1);
    let right_count = right.atom_count(&key).max(1);
    let common = left_count / gcd_u32(left_count, right_count) * right_count;
    let left_coefficient = common / left_count;
    let right_coefficient = common / right_count;

    let left_oxygen = left.atom_count("O") as i64 * i64::from(left_coefficient);
    let right_oxygen = right.atom_count("O") as i64 * i64::from(right_coefficient);
    let oxygen_delta = left_oxygen - right_oxygen;
    let water_left = positive(-oxygen_delta);
    let water_right = positive(oxygen_delta);

    let left_hydrogen =
        left.atom_count("H") as i64 * i64::from(left_coefficient) + i64::from(water_left) * 2;
    let right_hydrogen =
        right.atom_count("H") as i64 * i64::from(right_coefficient) + i64::from(water_right) * 2;
    let hydrogen_delta = left_hydrogen - right_hydrogen;
    let proton_left = positive(-hydrogen_delta);
    let proton_right = positive(hydrogen_delta);

    let left_charge = left.charge * left_coefficient as i32 + proton_left as i32;
    let right_charge = right.charge * right_coefficient as i32 + proton_right as i32;
    let charge_delta = left_charge - right_charge;
    if charge_delta == 0 {
        return None;
    }
    let electron_left = positive(i64::from(charge_delta));
    let electron_right = positive(-i64::from(charge_delta));

    let mut lhs = vec![term(left_coefficient, &left.formula)];
    append_term(&mut lhs, proton_left, "H+");
    append_term(&mut lhs, water_left, "H2O");
    append_term(&mut lhs, electron_left, "e-");
    let mut rhs = vec![term(right_coefficient, &right.formula)];
    append_term(&mut rhs, proton_right, "H+");
    append_term(&mut rhs, water_right, "H2O");
    append_term(&mut rhs, electron_right, "e-");

    let (ox, red) = if electron_left > 0 {
        (left.formula.clone(), right.formula.clone())
    } else {
        (right.formula.clone(), left.formula.clone())
    };
    Some(HalfEquation {
        ox,
        red,
        equation: format!("{} = {}", lhs.join(" + "), rhs.join(" + ")),
    })
}

fn shared_key(left: &Species, right: &Species) -> Option<String> {
    left.atoms
        .iter()
        .find(|(element, _)| {
            element != "H"
                && element != "O"
                && right
                    .atoms
                    .iter()
                    .any(|(candidate, _)| candidate == element)
        })
        .or_else(|| {
            left.atoms.iter().find(|(element, _)| {
                right
                    .atoms
                    .iter()
                    .any(|(candidate, _)| candidate == element)
            })
        })
        .map(|(element, _)| element.clone())
}

fn has_unbalanced_extra_elements(left: &Species, right: &Species, key: &str) -> bool {
    left.atoms
        .iter()
        .chain(right.atoms.iter())
        .filter(|(element, _)| element != key && element != "H" && element != "O")
        .any(|(element, _)| left.atom_count(element) != right.atom_count(element))
}

fn positive(value: i64) -> u32 {
    if value > 0 { value as u32 } else { 0 }
}

fn term(coefficient: u32, name: &str) -> String {
    if coefficient == 1 {
        String::from(name)
    } else {
        format!("{coefficient} {name}")
    }
}

fn append_term(terms: &mut Vec<String>, coefficient: u32, name: &str) {
    if coefficient > 0 {
        terms.push(term(coefficient, name));
    }
}
