pub struct FormulaPreset {
    pub title_fr: &'static str,
    pub title_en: &'static str,
    pub formula_hint: &'static str,
    pub expression: &'static str,
    pub target: Option<&'static str>,
}

pub const FORMULAS: &[FormulaPreset] = &[
    FormulaPreset {
        title_fr: "Masse volumique  rho=m/V",
        title_en: "Density  rho=m/V",
        formula_hint: "g.cm-3",
        expression: "500 g / 250 mL",
        target: Some("g.cm-3"),
    },
    FormulaPreset {
        title_fr: "Masse  m=rho*V",
        title_en: "Mass  m=rho*V",
        formula_hint: "g",
        expression: "1.2 g.cm-3 * 500 mL",
        target: Some("g"),
    },
    FormulaPreset {
        title_fr: "Quantite  n=m/M",
        title_en: "Amount  n=m/M",
        formula_hint: "mmol",
        expression: "18 g / 180 g.mol-1",
        target: Some("mmol"),
    },
    FormulaPreset {
        title_fr: "Quantite  n=C*V",
        title_en: "Amount  n=C*V",
        formula_hint: "mmol",
        expression: "0.5 mol.L-1 * 200 mL",
        target: Some("mmol"),
    },
    FormulaPreset {
        title_fr: "Concentration  C=n/V",
        title_en: "Concentration  C=n/V",
        formula_hint: "mol.L-1",
        expression: "25 mmol / 500 mL",
        target: Some("mol.L-1"),
    },
    FormulaPreset {
        title_fr: "Force  F=m*a",
        title_en: "Force  F=m*a",
        formula_hint: "N",
        expression: "75 kg * 9.81 m.s-2",
        target: Some("N"),
    },
    FormulaPreset {
        title_fr: "Pression  P=F/S",
        title_en: "Pressure  P=F/A",
        formula_hint: "bar",
        expression: "500 N / 25 cm2",
        target: Some("bar"),
    },
    FormulaPreset {
        title_fr: "Energie cinetique",
        title_en: "Kinetic energy",
        formula_hint: "kJ",
        expression: "0.5 * 1200 kg * (90 km/h)^2",
        target: Some("kJ"),
    },
    FormulaPreset {
        title_fr: "Vitesse moyenne  v=d/t",
        title_en: "Average speed  v=d/t",
        formula_hint: "km/h",
        expression: "10 km / 45 min",
        target: Some("km/h"),
    },
];

pub const TARGET_UNITS: &[&str] = &[
    "m", "km", "cm", "mm", "in", "ft", "mi", "L", "cL", "dL", "mL", "uL", "cm3", "m3", "g", "kg",
    "mg", "t", "lb", "oz", "s", "min", "h", "m/s", "km/h", "N", "kN", "mN", "Pa", "hPa", "kPa",
    "bar", "atm", "J", "kJ", "Wh", "kWh", "W", "kW", "mol", "mmol", "mol.L-1", "mmol.L-1",
    "g.cm-3", "kg.m-3", "g.L-1", "degC", "degF", "K",
];

pub const UNIT_GROUPS: &[(&str, &str, &[&str])] = &[
    (
        "Longueur & Surface",
        "Length & Area",
        &["mm", "cm", "m", "km", "in", "ft", "mi", "cm2", "m2", "ha"],
    ),
    (
        "Volume",
        "Volume",
        &["uL", "mL", "cL", "dL", "L", "cm3", "m3"],
    ),
    (
        "Masse & Force",
        "Mass & Force",
        &["mg", "g", "kg", "t", "oz", "lb", "mN", "N", "kN", "m.s-2"],
    ),
    (
        "Chimie",
        "Chemistry",
        &[
            "mmol", "mol", "g.mol-1", "mol.L-1", "mmol.L-1", "g.cm-3", "kg.m-3",
        ],
    ),
    (
        "Vitesse & Temps",
        "Speed & Time",
        &["ms", "s", "min", "h", "m/s", "km/h"],
    ),
    (
        "Energie, Pression & Elec",
        "Energy, Pressure & Electric",
        &[
            "J", "kJ", "Wh", "W", "Pa", "hPa", "bar", "V", "A", "Ohm", "degC", "degF", "K",
        ],
    ),
];
