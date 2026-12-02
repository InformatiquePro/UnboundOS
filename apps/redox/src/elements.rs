pub struct Element {
    pub z: u8,
    pub symbol: &'static str,
    pub name: &'static str,
}

pub const ELEMENTS: [Element; 118] = [
    Element { z: 1, symbol: "H", name: "Hydrogene" },
Element { z: 2, symbol: "He", name: "Helium" },
Element { z: 3, symbol: "Li", name: "Lithium" },
Element { z: 4, symbol: "Be", name: "Beryllium" },
Element { z: 5, symbol: "B", name: "Bore" },
Element { z: 6, symbol: "C", name: "Carbone" },
Element { z: 7, symbol: "N", name: "Azote" },
Element { z: 8, symbol: "O", name: "Oxygene" },
Element { z: 9, symbol: "F", name: "Fluor" },
Element { z: 10, symbol: "Ne", name: "Neon" },
Element { z: 11, symbol: "Na", name: "Sodium" },
Element { z: 12, symbol: "Mg", name: "Magnesium" },
Element { z: 13, symbol: "Al", name: "Aluminium" },
Element { z: 14, symbol: "Si", name: "Silicium" },
Element { z: 15, symbol: "P", name: "Phosphore" },
Element { z: 16, symbol: "S", name: "Soufre" },
Element { z: 17, symbol: "Cl", name: "Chlore" },
Element { z: 18, symbol: "Ar", name: "Argon" },
Element { z: 19, symbol: "K", name: "Potassium" },
Element { z: 20, symbol: "Ca", name: "Calcium" },
Element { z: 21, symbol: "Sc", name: "Scandium" },
Element { z: 22, symbol: "Ti", name: "Titane" },
Element { z: 23, symbol: "V", name: "Vanadium" },
Element { z: 24, symbol: "Cr", name: "Chrome" },
Element { z: 25, symbol: "Mn", name: "Manganese" },
Element { z: 26, symbol: "Fe", name: "Fer" },
Element { z: 27, symbol: "Co", name: "Cobalt" },
Element { z: 28, symbol: "Ni", name: "Nickel" },
Element { z: 29, symbol: "Cu", name: "Cuivre" },
Element { z: 30, symbol: "Zn", name: "Zinc" },
Element { z: 31, symbol: "Ga", name: "Gallium" },
Element { z: 32, symbol: "Ge", name: "Germanium" },
Element { z: 33, symbol: "As", name: "Arsenic" },
Element { z: 34, symbol: "Se", name: "Selenium" },
Element { z: 35, symbol: "Br", name: "Brome" },
Element { z: 36, symbol: "Kr", name: "Krypton" },
Element { z: 37, symbol: "Rb", name: "Rubidium" },
Element { z: 38, symbol: "Sr", name: "Strontium" },
Element { z: 39, symbol: "Y", name: "Yttrium" },
Element { z: 40, symbol: "Zr", name: "Zirconium" },
Element { z: 41, symbol: "Nb", name: "Niobium" },
Element { z: 42, symbol: "Mo", name: "Molybdene" },
Element { z: 43, symbol: "Tc", name: "Technetium" },
Element { z: 44, symbol: "Ru", name: "Ruthenium" },
Element { z: 45, symbol: "Rh", name: "Rhodium" },
Element { z: 46, symbol: "Pd", name: "Palladium" },
Element { z: 47, symbol: "Ag", name: "Argent" },
Element { z: 48, symbol: "Cd", name: "Cadmium" },
Element { z: 49, symbol: "In", name: "Indium" },
Element { z: 50, symbol: "Sn", name: "Etain" },
Element { z: 51, symbol: "Sb", name: "Antimoine" },
Element { z: 52, symbol: "Te", name: "Tellure" },
Element { z: 53, symbol: "I", name: "Iode" },
Element { z: 54, symbol: "Xe", name: "Xenon" },
Element { z: 55, symbol: "Cs", name: "Cesium" },
Element { z: 56, symbol: "Ba", name: "Baryum" },
Element { z: 57, symbol: "La", name: "Lanthane" },
Element { z: 58, symbol: "Ce", name: "Cerium" },
Element { z: 59, symbol: "Pr", name: "Praseodyme" },
Element { z: 60, symbol: "Nd", name: "Neodyme" },
Element { z: 61, symbol: "Pm", name: "Promethium" },
Element { z: 62, symbol: "Sm", name: "Samarium" },
Element { z: 63, symbol: "Eu", name: "Europium" },
Element { z: 64, symbol: "Gd", name: "Gadolinium" },
Element { z: 65, symbol: "Tb", name: "Terbium" },
Element { z: 66, symbol: "Dy", name: "Dysprosium" },
Element { z: 67, symbol: "Ho", name: "Holmium" },
Element { z: 68, symbol: "Er", name: "Erbium" },
Element { z: 69, symbol: "Tm", name: "Thulium" },
Element { z: 70, symbol: "Yb", name: "Ytterbium" },
Element { z: 71, symbol: "Lu", name: "Lutecium" },
Element { z: 72, symbol: "Hf", name: "Hafnium" },
Element { z: 73, symbol: "Ta", name: "Tantale" },
Element { z: 74, symbol: "W", name: "Tungstene" },
Element { z: 75, symbol: "Re", name: "Rhenium" },
Element { z: 76, symbol: "Os", name: "Osmium" },
Element { z: 77, symbol: "Ir", name: "Iridium" },
Element { z: 78, symbol: "Pt", name: "Platine" },
Element { z: 79, symbol: "Au", name: "Or" },
Element { z: 80, symbol: "Hg", name: "Mercure" },
Element { z: 81, symbol: "Tl", name: "Thallium" },
Element { z: 82, symbol: "Pb", name: "Plomb" },
Element { z: 83, symbol: "Bi", name: "Bismuth" },
Element { z: 84, symbol: "Po", name: "Polonium" },
Element { z: 85, symbol: "At", name: "Astate" },
Element { z: 86, symbol: "Rn", name: "Radon" },
Element { z: 87, symbol: "Fr", name: "Francium" },
Element { z: 88, symbol: "Ra", name: "Radium" },
Element { z: 89, symbol: "Ac", name: "Actinium" },
Element { z: 90, symbol: "Th", name: "Thorium" },
Element { z: 91, symbol: "Pa", name: "Protactinium" },
Element { z: 92, symbol: "U", name: "Uranium" },
Element { z: 93, symbol: "Np", name: "Neptunium" },
Element { z: 94, symbol: "Pu", name: "Plutonium" },
Element { z: 95, symbol: "Am", name: "Americium" },
Element { z: 96, symbol: "Cm", name: "Curium" },
Element { z: 97, symbol: "Bk", name: "Berkelium" },
Element { z: 98, symbol: "Cf", name: "Californium" },
Element { z: 99, symbol: "Es", name: "Einsteinium" },
Element { z: 100, symbol: "Fm", name: "Fermium" },
Element { z: 101, symbol: "Md", name: "Mendelevium" },
Element { z: 102, symbol: "No", name: "Nobelium" },
Element { z: 103, symbol: "Lr", name: "Lawrencium" },
Element { z: 104, symbol: "Rf", name: "Rutherfordium" },
Element { z: 105, symbol: "Db", name: "Dubnium" },
Element { z: 106, symbol: "Sg", name: "Seaborgium" },
Element { z: 107, symbol: "Bh", name: "Bohrium" },
Element { z: 108, symbol: "Hs", name: "Hassium" },
Element { z: 109, symbol: "Mt", name: "Meitnerium" },
Element { z: 110, symbol: "Ds", name: "Darmstadtium" },
Element { z: 111, symbol: "Rg", name: "Roentgenium" },
Element { z: 112, symbol: "Cn", name: "Copernicium" },
Element { z: 113, symbol: "Nh", name: "Nihonium" },
Element { z: 114, symbol: "Fl", name: "Flerovium" },
Element { z: 115, symbol: "Mc", name: "Moscovium" },
Element { z: 116, symbol: "Lv", name: "Livermorium" },
Element { z: 117, symbol: "Ts", name: "Tennessine" },
Element { z: 118, symbol: "Og", name: "Oganesson" },
];

pub fn matches_query(el: &Element, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    contains_ignore_ascii_case(el.symbol, query) || contains_ignore_ascii_case(el.name, query)
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > h.len() {
        return false;
    }
    for i in 0..=(h.len() - n.len()) {
        let mut ok = true;
        for j in 0..n.len() {
            if !h[i + j].eq_ignore_ascii_case(&n[j]) {
                ok = false;
                break;
            }
        }
        if ok {
            return true;
        }
    }
    false
}
