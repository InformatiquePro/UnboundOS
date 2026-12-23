use alloc::{string::String, vec::Vec};

use crate::{
    dimension::Quantity, error::EvalError, formatting::format_number,
    unit_parser::parse_unit_expression,
};

#[derive(Clone, Debug)]
pub struct ConversionItem {
    pub unit_label: String,
    pub formatted_value: String,
}

#[derive(Clone, Debug)]
pub struct EvalOutput {
    pub dimension_name: &'static str,
    pub si_unit: String,
    pub si_value: String,
    pub explicit_target: Option<ConversionItem>,
    pub input_unit_suggestions: Vec<ConversionItem>,
    pub suggestions: Vec<ConversionItem>,
}

pub fn convert_to(quantity: Quantity, unit: &str) -> Result<ConversionItem, EvalError> {
    let parsed = parse_unit_expression(unit)?;
    if parsed.dimension != quantity.dimension {
        return Err(EvalError::IncompatibleTargetUnit);
    }
    let value = (quantity.value - parsed.offset) / parsed.factor;
    if !value.is_finite() {
        return Err(EvalError::NonFiniteResult);
    }
    Ok(ConversionItem {
        unit_label: String::from(unit),
        formatted_value: format_number(value),
    })
}

pub fn build_suggestions(quantity: Quantity, already_shown: &[String]) -> Vec<ConversionItem> {
    let candidates: &[&str] = match quantity.dimension.0 {
        [1, 0, 0, 0, 0, 0] => &["mm", "cm", "m", "km", "in", "ft", "mi"],
        [2, 0, 0, 0, 0, 0] => &["mm2", "cm2", "m2", "ha", "km2"],
        [3, 0, 0, 0, 0, 0] => &["uL", "mL", "cL", "dL", "L", "cm3", "m3"],
        [0, 1, 0, 0, 0, 0] => &["mg", "g", "kg", "t", "oz", "lb"],
        [0, 0, 1, 0, 0, 0] => &["ms", "s", "min", "h", "d"],
        [1, 0, -1, 0, 0, 0] => &["m/s", "km/h", "cm/s", "mi/h"],
        [1, 1, -2, 0, 0, 0] => &["mN", "N", "daN", "kN"],
        [-1, 1, -2, 0, 0, 0] => &["Pa", "hPa", "kPa", "bar", "atm", "mmHg"],
        [2, 1, -2, 0, 0, 0] => &["mJ", "J", "kJ", "cal", "kcal", "Wh", "kWh", "eV"],
        [2, 1, -3, 0, 0, 0] => &["mW", "W", "kW", "MW"],
        [0, 0, 0, 0, 1, 0] => &["K", "degC", "degF"],
        [0, 0, 0, 0, 0, 1] => &["nmol", "umol", "mmol", "mol"],
        [-3, 0, 0, 0, 0, 1] => &["mol.m-3", "mmol.L-1", "mol.L-1", "umol.mL-1"],
        [-3, 1, 0, 0, 0, 0] => &["g.L-1", "g.cm-3", "kg.m-3"],
        [0, 1, 0, 0, 0, -1] => &["g.mol-1", "kg.mol-1"],
        _ => &[],
    };

    candidates
        .iter()
        .filter(|candidate| !already_shown.iter().any(|shown| shown == **candidate))
        .filter_map(|candidate| convert_to(quantity, candidate).ok())
        .collect()
}
