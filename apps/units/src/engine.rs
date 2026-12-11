use alloc::{string::String, vec::Vec};

use crate::{
    conversion::{EvalOutput, build_suggestions, convert_to},
    error::EvalError,
    formatting::format_number,
    lexer::{Token, tokenize},
    normalize::normalize_input,
    parser::parse,
    request::split_request,
    unit_parser::parse_unit_expression,
};

pub fn evaluate(input: &str, en: bool) -> Result<EvalOutput, EvalError> {
    let normalized = normalize_input(input);
    let request = split_request(&normalized)?;
    let tokens = tokenize(request.expression)?;
    let quantity = parse(&tokens)?;

    let explicit_target = request
        .target
        .map(|target| {
            convert_to(quantity, target).map_err(|error| match error {
                EvalError::UnknownUnit | EvalError::InvalidUnit => EvalError::UnknownTargetUnit,
                other => other,
            })
        })
        .transpose()?;

    let (input_unit_suggestions, seen_units) = input_suggestions(quantity, &tokens);
    Ok(EvalOutput {
        dimension_name: quantity.dimension.name(en),
        si_unit: quantity.dimension.si_label(),
        si_value: format_number(quantity.value),
        explicit_target,
        input_unit_suggestions,
        suggestions: build_suggestions(quantity, &seen_units),
    })
}

fn input_suggestions(
    quantity: crate::dimension::Quantity,
    tokens: &[Token],
) -> (Vec<crate::conversion::ConversionItem>, Vec<String>) {
    let mut suggestions = Vec::new();
    let mut seen = Vec::new();
    for token in tokens {
        let Token::Unit(unit) = token else {
            continue;
        };
        if seen.iter().any(|existing| existing == unit) {
            continue;
        }
        let Ok(parsed) = parse_unit_expression(unit) else {
            continue;
        };
        if parsed.dimension != quantity.dimension {
            continue;
        }
        seen.push(unit.clone());
        if let Ok(item) = convert_to(quantity, unit) {
            suggestions.push(item);
        }
    }
    (suggestions, seen)
}
