#[derive(Clone, Copy)]
pub struct Element {
    pub z: u8,
    pub symbol: &'static str,
}

impl Element {
    /// The element's name in the current language.
    pub fn name(&self) -> &'static str {
        crate::chemistry::get().element_names[usize::from(self.z) - 1]
    }
}

#[rustfmt::skip]
const SYMBOLS: [&str; 118] = [
    "H", "He", "Li", "Be", "B", "C", "N", "O", "F", "Ne",
    "Na", "Mg", "Al", "Si", "P", "S", "Cl", "Ar",
    "K", "Ca", "Sc", "Ti", "V", "Cr", "Mn", "Fe", "Co", "Ni", "Cu", "Zn",
    "Ga", "Ge", "As", "Se", "Br", "Kr",
    "Rb", "Sr", "Y", "Zr", "Nb", "Mo", "Tc", "Ru", "Rh", "Pd", "Ag", "Cd",
    "In", "Sn", "Sb", "Te", "I", "Xe",
    "Cs", "Ba", "La", "Ce", "Pr", "Nd", "Pm", "Sm", "Eu", "Gd", "Tb", "Dy",
    "Ho", "Er", "Tm", "Yb", "Lu",
    "Hf", "Ta", "W", "Re", "Os", "Ir", "Pt", "Au", "Hg", "Tl", "Pb", "Bi",
    "Po", "At", "Rn",
    "Fr", "Ra", "Ac", "Th", "Pa", "U", "Np", "Pu", "Am", "Cm", "Bk", "Cf",
    "Es", "Fm", "Md", "No", "Lr",
    "Rf", "Db", "Sg", "Bh", "Hs", "Mt", "Ds", "Rg", "Cn", "Nh", "Fl", "Mc",
    "Lv", "Ts", "Og",
];

const fn build_elements() -> [Element; 118] {
    let mut elements = [Element { z: 1, symbol: "H" }; 118];
    let mut index = 0;
    while index < SYMBOLS.len() {
        elements[index] = Element {
            z: (index + 1) as u8,
            symbol: SYMBOLS[index],
        };
        index += 1;
    }
    elements
}

pub const ELEMENTS: [Element; 118] = build_elements();

pub fn is_element_symbol(symbol: &str) -> bool {
    SYMBOLS.contains(&symbol)
}

pub fn matches_query(element: &Element, query: &str) -> bool {
    query.is_empty()
        || contains_ignore_ascii_case(element.symbol, query)
        || contains_ignore_ascii_case(element.name(), query)
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.len() > haystack.len() {
        return false;
    }
    (0..=haystack.len() - needle.len()).any(|start| {
        haystack[start..start + needle.len()]
            .iter()
            .zip(needle)
            .all(|(left, right)| left.eq_ignore_ascii_case(right))
    })
}
