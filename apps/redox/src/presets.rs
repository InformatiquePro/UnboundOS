pub const FREQUENT_ITEMS: [&str; 24] = [
    "-> ", "O2", "CO2", "H2O", "CH4", "C3H8", "H+", "HO-", "HCl", "NH3", "MnO4-", "Mn2+", "Fe2+",
    "Fe3+", "Cu2+", "Cu", "Cr2O7^2-", "Cr3+", "I2", "I-", "S2O3^2-", "S4O6^2-", "(", ")",
];

pub struct EquationPreset {
    pub title_fr: &'static str,
    pub title_en: &'static str,
    pub equation: &'static str,
}

pub const EQUATION_PRESETS: [EquationPreset; 4] = [
    EquationPreset {
        title_fr: "Combustion du propane",
        title_en: "Propane combustion",
        equation: "C3H8 + O2 -> CO2 + H2O",
    },
    EquationPreset {
        title_fr: "Permanganate et fer(II)",
        title_en: "Permanganate and iron(II)",
        equation: "Fe2+ + MnO4- + H+ -> Fe3+ + Mn2+ + H2O",
    },
    EquationPreset {
        title_fr: "Dichromate et iodure",
        title_en: "Dichromate and iodide",
        equation: "Cr2O7^2- + H+ + I- -> Cr3+ + H2O + I2",
    },
    EquationPreset {
        title_fr: "Neutralisation",
        title_en: "Neutralization",
        equation: "Ca(OH)2 + HCl -> CaCl2 + H2O",
    },
];
