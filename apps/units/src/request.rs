use alloc::string::{String, ToString};

use crate::error::EvalError;

pub struct ConversionRequest<'a> {
    pub expression: &'a str,
    pub target: Option<&'a str>,
}

pub fn split_request(input: &str) -> Result<ConversionRequest<'_>, EvalError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(EvalError::EmptyExpression);
    }

    let Some((position, marker_len)) = find_marker(trimmed) else {
        return Ok(ConversionRequest {
            expression: trimmed,
            target: None,
        });
    };
    let expression = trimmed[..position].trim();
    let target = trimmed[position + marker_len..].trim();
    if expression.is_empty() {
        return Err(EvalError::EmptyExpression);
    }
    if target.is_empty() {
        return Err(EvalError::MissingTargetUnit);
    }
    Ok(ConversionRequest {
        expression,
        target: Some(target),
    })
}

pub fn expression_without_target(input: &str) -> String {
    let trimmed = input.trim();
    find_marker(trimmed)
        .map_or(trimmed, |(position, _)| trimmed[..position].trim())
        .to_string()
}

pub fn has_conversion_marker(input: &str) -> bool {
    find_marker(input.trim()).is_some()
}

fn find_marker(input: &str) -> Option<(usize, usize)> {
    if let Some(position) = input.find("->") {
        return Some((position, 2));
    }
    for marker in [" en ", " to "] {
        if let Some(position) = input.find(marker) {
            return Some((position, marker.len()));
        }
    }
    input.rfind(" in ").map(|position| (position, 4))
}
