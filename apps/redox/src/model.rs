use alloc::{string::String, vec::Vec};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Species {
    pub formula: String,
    pub atoms: Vec<(String, u32)>,
    pub charge: i32,
}

impl Species {
    pub fn atom_count(&self, symbol: &str) -> u32 {
        self.atoms
            .iter()
            .find(|(element, _)| element == symbol)
            .map_or(0, |(_, count)| *count)
    }

    pub fn same_identity(&self, other: &Self) -> bool {
        self.charge == other.charge && self.atoms == other.atoms
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Equation {
    pub lhs: Vec<Species>,
    pub rhs: Vec<Species>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HalfEquation {
    pub ox: String,
    pub red: String,
    pub equation: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnalysisResult {
    pub balanced_equation: Option<String>,
    pub pairs: Vec<HalfEquation>,
    pub spectators: Vec<String>,
}
