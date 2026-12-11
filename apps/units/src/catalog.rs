use crate::dimension::Dim;

#[derive(Clone, Copy)]
pub struct UnitDef {
    pub factor: f64,
    pub offset: f64,
    pub dimension: Dim,
}

struct CatalogEntry {
    symbol: &'static str,
    unit: UnitDef,
    allow_prefix: bool,
}

macro_rules! unit {
    ($symbol:literal, $factor:expr, $offset:expr, $dimension:expr, $prefix:expr) => {
        CatalogEntry {
            symbol: $symbol,
            unit: UnitDef {
                factor: $factor,
                offset: $offset,
                dimension: $dimension,
            },
            allow_prefix: $prefix,
        }
    };
}

const UNITS: &[CatalogEntry] = &[
    unit!("m", 1.0, 0.0, Dim::LENGTH, true),
    unit!("in", 0.0254, 0.0, Dim::LENGTH, false),
    unit!("ft", 0.3048, 0.0, Dim::LENGTH, false),
    unit!("yd", 0.9144, 0.0, Dim::LENGTH, false),
    unit!("mi", 1609.344, 0.0, Dim::LENGTH, false),
    unit!("au", 1.495978707e11, 0.0, Dim::LENGTH, false),
    unit!("ly", 9.46073047258e15, 0.0, Dim::LENGTH, false),
    unit!("ha", 10_000.0, 0.0, Dim([2, 0, 0, 0, 0, 0]), false),
    unit!("L", 1e-3, 0.0, Dim([3, 0, 0, 0, 0, 0]), true),
    unit!("l", 1e-3, 0.0, Dim([3, 0, 0, 0, 0, 0]), true),
    unit!("g", 1e-3, 0.0, Dim::MASS, true),
    unit!("t", 1000.0, 0.0, Dim::MASS, false),
    unit!("lb", 0.45359237, 0.0, Dim::MASS, false),
    unit!("oz", 0.028349523125, 0.0, Dim::MASS, false),
    unit!("u", 1.6605390666e-27, 0.0, Dim::MASS, false),
    unit!("s", 1.0, 0.0, Dim::TIME, true),
    unit!("min", 60.0, 0.0, Dim::TIME, false),
    unit!("h", 3600.0, 0.0, Dim::TIME, false),
    unit!("d", 86_400.0, 0.0, Dim::TIME, false),
    unit!("j", 86_400.0, 0.0, Dim::TIME, false),
    unit!("Hz", 1.0, 0.0, Dim([0, 0, -1, 0, 0, 0]), true),
    unit!("N", 1.0, 0.0, Dim([1, 1, -2, 0, 0, 0]), true),
    unit!("dyn", 1e-5, 0.0, Dim([1, 1, -2, 0, 0, 0]), false),
    unit!("Pa", 1.0, 0.0, Dim([-1, 1, -2, 0, 0, 0]), true),
    unit!("bar", 1e5, 0.0, Dim([-1, 1, -2, 0, 0, 0]), true),
    unit!("atm", 101_325.0, 0.0, Dim([-1, 1, -2, 0, 0, 0]), false),
    unit!("mmHg", 133.322387415, 0.0, Dim([-1, 1, -2, 0, 0, 0]), false),
    unit!("J", 1.0, 0.0, Dim([2, 1, -2, 0, 0, 0]), true),
    unit!("cal", 4.184, 0.0, Dim([2, 1, -2, 0, 0, 0]), true),
    unit!("Wh", 3600.0, 0.0, Dim([2, 1, -2, 0, 0, 0]), true),
    unit!("eV", 1.602176634e-19, 0.0, Dim([2, 1, -2, 0, 0, 0]), true),
    unit!("W", 1.0, 0.0, Dim([2, 1, -3, 0, 0, 0]), true),
    unit!("A", 1.0, 0.0, Dim::CURRENT, true),
    unit!("C", 1.0, 0.0, Dim([0, 0, 1, 1, 0, 0]), true),
    unit!("V", 1.0, 0.0, Dim([2, 1, -3, -1, 0, 0]), true),
    unit!("Ohm", 1.0, 0.0, Dim([2, 1, -3, -2, 0, 0]), true),
    unit!("K", 1.0, 0.0, Dim::TEMPERATURE, false),
    unit!("degC", 1.0, 273.15, Dim::TEMPERATURE, false),
    unit!(
        "degF",
        5.0 / 9.0,
        255.37222222222223,
        Dim::TEMPERATURE,
        false
    ),
    unit!("mol", 1.0, 0.0, Dim::AMOUNT, true),
    unit!("M", 1000.0, 0.0, Dim([-3, 0, 0, 0, 0, 1]), true),
];

const PREFIXES: &[(&str, f64)] = &[
    ("da", 1e1),
    ("G", 1e9),
    ("M", 1e6),
    ("k", 1e3),
    ("h", 1e2),
    ("d", 1e-1),
    ("c", 1e-2),
    ("m", 1e-3),
    ("u", 1e-6),
    ("n", 1e-9),
    ("p", 1e-12),
];

pub fn lookup_unit(symbol: &str) -> Option<UnitDef> {
    if let Some(entry) = UNITS.iter().find(|entry| entry.symbol == symbol) {
        return Some(entry.unit);
    }
    for (prefix, multiplier) in PREFIXES {
        let Some(base_symbol) = symbol.strip_prefix(prefix) else {
            continue;
        };
        if base_symbol.is_empty() {
            continue;
        }
        if let Some(entry) = UNITS.iter().find(|entry| {
            entry.allow_prefix && entry.symbol == base_symbol && entry.unit.offset == 0.0
        }) {
            let mut unit = entry.unit;
            unit.factor *= multiplier;
            return Some(unit);
        }
    }
    None
}
