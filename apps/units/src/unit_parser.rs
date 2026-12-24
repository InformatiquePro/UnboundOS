use crate::{catalog::lookup_unit, dimension::Dim, error::EvalError, math_bridge};

#[derive(Clone, Copy, Debug)]
pub struct ParsedUnit {
    pub factor: f64,
    pub offset: f64,
    pub dimension: Dim,
}

pub fn parse_unit_expression(raw: &str) -> Result<ParsedUnit, EvalError> {
    let expression = raw.trim();
    if expression.is_empty() {
        return Ok(ParsedUnit {
            factor: 1.0,
            offset: 0.0,
            dimension: Dim::NONE,
        });
    }
    if expression.ends_with(['.', '*', '/']) {
        return Err(EvalError::InvalidUnit);
    }
    if let Some(unit) = lookup_unit(expression) {
        return Ok(ParsedUnit {
            factor: unit.factor,
            offset: unit.offset,
            dimension: unit.dimension,
        });
    }

    let bytes = expression.as_bytes();
    let mut position = 0;
    let mut denominator = false;
    let mut factor = 1.0;
    let mut dimension = Dim::NONE;
    let mut found_unit = false;
    let mut last_was_slash = false;

    while position < bytes.len() {
        skip_product_separators(bytes, &mut position);
        if position >= bytes.len() {
            break;
        }
        if bytes[position] == b'/' {
            if !found_unit || last_was_slash {
                return Err(EvalError::InvalidUnit);
            }
            denominator = true;
            last_was_slash = true;
            position += 1;
            continue;
        }

        let start = position;
        while position < bytes.len() && bytes[position].is_ascii_alphabetic() {
            position += 1;
        }
        if start == position {
            return Err(EvalError::InvalidUnit);
        }
        let symbol = &expression[start..position];
        let unit = lookup_unit(symbol).ok_or(EvalError::UnknownUnit)?;
        if unit.offset != 0.0 {
            return Err(EvalError::NonComposableTemperature);
        }

        let mut exponent = parse_exponent(bytes, &mut position)?;
        if denominator {
            exponent = -exponent;
        }
        factor = math_bridge::multiply(factor, math_bridge::power(unit.factor, exponent)?)?;
        dimension = dimension.multiply(unit.dimension.power(exponent));
        found_unit = true;
        last_was_slash = false;

        if position < bytes.len() && !is_separator(bytes[position]) {
            return Err(EvalError::InvalidUnit);
        }
    }

    if !found_unit {
        return Err(EvalError::InvalidUnit);
    }
    Ok(ParsedUnit {
        factor,
        offset: 0.0,
        dimension,
    })
}

fn parse_exponent(bytes: &[u8], position: &mut usize) -> Result<i8, EvalError> {
    let had_caret = bytes.get(*position) == Some(&b'^');
    if had_caret {
        *position += 1;
    }
    let mut sign = 1i8;
    let mut had_sign = false;
    if bytes.get(*position) == Some(&b'-') {
        sign = -1;
        had_sign = true;
        *position += 1;
    } else if bytes.get(*position) == Some(&b'+') {
        had_sign = true;
        *position += 1;
    }

    let start = *position;
    let mut magnitude = 0i8;
    while let Some(digit) = bytes.get(*position).filter(|digit| digit.is_ascii_digit()) {
        magnitude = magnitude
            .checked_mul(10)
            .and_then(|value| value.checked_add((*digit - b'0') as i8))
            .ok_or(EvalError::InvalidExponent)?;
        *position += 1;
    }
    if start == *position {
        if had_caret || had_sign {
            return Err(EvalError::InvalidExponent);
        }
        return Ok(1);
    }
    Ok(sign * magnitude)
}

fn skip_product_separators(bytes: &[u8], position: &mut usize) {
    while bytes
        .get(*position)
        .is_some_and(|byte| matches!(byte, b' ' | b'.' | b'*'))
    {
        *position += 1;
    }
}

fn is_separator(byte: u8) -> bool {
    matches!(byte, b' ' | b'.' | b'*' | b'/')
}
