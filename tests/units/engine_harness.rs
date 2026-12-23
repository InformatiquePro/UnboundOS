extern crate alloc;

#[path = "../../apps/units/src/catalog.rs"]
mod catalog;
#[path = "../../apps/units/src/conversion.rs"]
mod conversion;
#[path = "../../apps/units/src/dimension.rs"]
mod dimension;
#[path = "../../apps/units/src/engine.rs"]
mod engine;
#[path = "../../apps/units/src/error.rs"]
mod error;
#[path = "../../apps/units/src/formatting.rs"]
mod formatting;
#[path = "../../apps/units/src/lexer.rs"]
mod lexer;
#[path = "../../apps/units/src/normalize.rs"]
mod normalize;
#[path = "../../apps/units/src/parser.rs"]
mod parser;
#[path = "../../apps/units/src/presets.rs"]
mod presets;
#[path = "../../apps/units/src/request.rs"]
mod request;
#[path = "../../apps/units/src/unit_parser.rs"]
mod unit_parser;

use engine::evaluate;
use error::EvalError;

fn converted(input: &str) -> (String, String) {
    let output = evaluate(input, false).unwrap_or_else(|error| panic!("{input:?}: {error:?}"));
    let target = output.explicit_target.expect("missing explicit target");
    (target.formatted_value, target.unit_label)
}

fn assert_conversion(input: &str, value: &str, unit: &str) {
    assert_eq!(
        converted(input),
        (String::from(value), String::from(unit)),
        "{input}"
    );
}

#[test]
fn converts_common_physical_quantities() {
    let cases = [
        ("1 km en m", "1000", "m"),
        ("2.5 m en cm", "250", "cm"),
        ("1 L en mL", "1000", "mL"),
        ("2500 cm3 en L", "2.5", "L"),
        ("2 kg en g", "2000", "g"),
        ("2 h 30 min en min", "150", "min"),
        ("100 km/h en m/s", "27.777778", "m/s"),
        ("1 ha en m2", "10000", "m2"),
        ("1 kWh en J", "3600000", "J"),
        ("1 atm en Pa", "101325", "Pa"),
        ("1000 W en kW", "1", "kW"),
        ("1000 Hz en kHz", "1", "kHz"),
        ("1 lb en kg", "0.453592", "kg"),
    ];
    for (input, value, unit) in cases {
        assert_conversion(input, value, unit);
    }
}

#[test]
fn accepts_scientific_and_unicode_user_notation() {
    let cases = [
        ("1,5 L en mL", "1500", "mL"),
        ("250 µL en mL", "0.25", "mL"),
        ("250 μL → mL", "0.25", "mL"),
        ("1×10^3 m en km", "1", "km"),
        ("10 m² en cm2", "100000", "cm2"),
        ("9 mol·L⁻¹ en mmol/L", "9000", "mmol/L"),
        ("9 mol.L^-1 in mmol.L^-1", "9000", "mmol.L^-1"),
        ("5 ft 2 in en cm", "157.48", "cm"),
    ];
    for (input, value, unit) in cases {
        assert_conversion(input, value, unit);
    }
}

#[test]
fn handles_chemistry_formulas() {
    let cases = [
        ("500 g / 250 mL -> g.cm-3", "2", "g.cm-3"),
        ("1.2 g.cm-3 * 500 mL -> g", "600", "g"),
        ("18 g / 180 g.mol-1 -> mmol", "100", "mmol"),
        ("0.5 mol.L-1 * 200 mL -> mmol", "100", "mmol"),
        ("25 mmol / 500 mL -> mol.L-1", "0.05", "mol.L-1"),
    ];
    for (input, value, unit) in cases {
        assert_conversion(input, value, unit);
    }
}

#[test]
fn handles_expression_powers_and_all_presets() {
    assert_conversion("0.5 * 1200 kg * (90 km/h)^2 -> kJ", "375", "kJ");
    assert_conversion("2 m^2 -> cm2", "20000", "cm2");
    assert_conversion("(3 m)^3 -> L", "27000", "L");
    for preset in presets::FORMULAS {
        let input = match preset.target {
            Some(target) => format!("{} -> {target}", preset.expression),
            None => String::from(preset.expression),
        };
        evaluate(&input, false)
            .unwrap_or_else(|error| panic!("preset {:?} failed: {error:?}", preset.title_en));
    }
}

#[test]
fn converts_temperatures_including_negative_values() {
    let cases = [
        ("0 °C en K", "273.15", "K"),
        ("100 degC en degF", "212", "degF"),
        ("32 degF en degC", "0", "degC"),
        ("-40 degC en degF", "-40", "degF"),
        ("-40 degF en degC", "-40", "degC"),
    ];
    for (input, value, unit) in cases {
        assert_conversion(input, value, unit);
    }
}

#[test]
fn reports_unknown_and_incompatible_units_precisely() {
    assert_eq!(
        evaluate("1 banane", false).unwrap_err(),
        EvalError::UnknownUnit
    );
    assert_eq!(
        evaluate("1 m en banane", false).unwrap_err(),
        EvalError::UnknownTargetUnit
    );
    assert_eq!(
        evaluate("9 mol.L-1 en mL", false).unwrap_err(),
        EvalError::IncompatibleTargetUnit
    );
    assert_eq!(
        evaluate("1 m + 1 s", false).unwrap_err(),
        EvalError::IncompatibleAddition
    );
    assert_eq!(
        evaluate("2 kg 3 m", false).unwrap_err(),
        EvalError::IncompatibleAdjacentQuantities
    );
}

#[test]
fn rejects_malformed_or_unsafe_expressions() {
    let cases = [
        ("", EvalError::EmptyExpression),
        ("1/0 m", EvalError::DivisionByZero),
        ("(2 m", EvalError::UnclosedParenthesis),
        ("1.2.3 m", EvalError::UnexpectedSyntax),
        ("2 m ->", EvalError::MissingTargetUnit),
        ("2 m^", EvalError::InvalidExponent),
        ("2 m^1.5", EvalError::InvalidUnit),
        ("2 @ m", EvalError::UnknownCharacter),
        ("1e309 m", EvalError::InvalidNumber),
        ("1e308 km", EvalError::NonFiniteResult),
        ("1e308^2", EvalError::NonFiniteResult),
        ("1 m -> /s", EvalError::UnknownTargetUnit),
        ("1 m -> m//s", EvalError::UnknownTargetUnit),
    ];
    for (input, expected) in cases {
        assert_eq!(evaluate(input, false).unwrap_err(), expected, "{input}");
    }
}

#[test]
fn unary_minus_has_lower_precedence_than_power() {
    let output = evaluate("-2^2", false).unwrap();
    assert_eq!(output.si_value, "-4");
    let grouped = evaluate("(-2)^2", false).unwrap();
    assert_eq!(grouped.si_value, "4");
}

#[test]
fn suggestions_keep_the_original_and_common_units() {
    let output = evaluate("48 m + 8 km", false).unwrap();
    let input_units: Vec<&str> = output
        .input_unit_suggestions
        .iter()
        .map(|item| item.unit_label.as_str())
        .collect();
    assert_eq!(input_units, ["m", "km"]);
    assert!(
        output
            .suggestions
            .iter()
            .any(|item| item.unit_label == "cm")
    );
    assert_eq!(output.dimension_name, "Longueur");
    assert_eq!(output.si_unit, "m");
    assert_eq!(output.si_value, "8048");
}

#[test]
fn english_labels_and_errors_remain_available() {
    assert_eq!(evaluate("1 m", true).unwrap().dimension_name, "Length");
    assert_eq!(
        EvalError::UnknownTargetUnit.message(true),
        "Unknown target unit"
    );
    assert_eq!(
        EvalError::IncompatibleTargetUnit.message(false),
        "Unite cible incompatible"
    );
}
