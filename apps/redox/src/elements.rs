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

pub const ELEMENTS: [Element; 118] = [
    Element { z: 1, symbol: "H" },
Element { z: 2, symbol: "He" },
Element { z: 3, symbol: "Li" },
Element { z: 4, symbol: "Be" },
Element { z: 5, symbol: "B" },
Element { z: 6, symbol: "C" },
Element { z: 7, symbol: "N" },
Element { z: 8, symbol: "O" },
Element { z: 9, symbol: "F" },
Element { z: 10, symbol: "Ne" },
Element { z: 11, symbol: "Na" },
Element { z: 12, symbol: "Mg" },
Element { z: 13, symbol: "Al" },
Element { z: 14, symbol: "Si" },
Element { z: 15, symbol: "P" },
Element { z: 16, symbol: "S" },
Element { z: 17, symbol: "Cl" },
Element { z: 18, symbol: "Ar" },
Element { z: 19, symbol: "K" },
Element { z: 20, symbol: "Ca" },
Element { z: 21, symbol: "Sc" },
Element { z: 22, symbol: "Ti" },
Element { z: 23, symbol: "V" },
Element { z: 24, symbol: "Cr" },
Element { z: 25, symbol: "Mn" },
Element { z: 26, symbol: "Fe" },
Element { z: 27, symbol: "Co" },
Element { z: 28, symbol: "Ni" },
Element { z: 29, symbol: "Cu" },
Element { z: 30, symbol: "Zn" },
Element { z: 31, symbol: "Ga" },
Element { z: 32, symbol: "Ge" },
Element { z: 33, symbol: "As" },
Element { z: 34, symbol: "Se" },
Element { z: 35, symbol: "Br" },
Element { z: 36, symbol: "Kr" },
Element { z: 37, symbol: "Rb" },
Element { z: 38, symbol: "Sr" },
Element { z: 39, symbol: "Y" },
Element { z: 40, symbol: "Zr" },
Element { z: 41, symbol: "Nb" },
Element { z: 42, symbol: "Mo" },
Element { z: 43, symbol: "Tc" },
Element { z: 44, symbol: "Ru" },
Element { z: 45, symbol: "Rh" },
Element { z: 46, symbol: "Pd" },
Element { z: 47, symbol: "Ag" },
Element { z: 48, symbol: "Cd" },
Element { z: 49, symbol: "In" },
Element { z: 50, symbol: "Sn" },
Element { z: 51, symbol: "Sb" },
Element { z: 52, symbol: "Te" },
Element { z: 53, symbol: "I" },
Element { z: 54, symbol: "Xe" },
Element { z: 55, symbol: "Cs" },
Element { z: 56, symbol: "Ba" },
Element { z: 57, symbol: "La" },
Element { z: 58, symbol: "Ce" },
Element { z: 59, symbol: "Pr" },
Element { z: 60, symbol: "Nd" },
Element { z: 61, symbol: "Pm" },
Element { z: 62, symbol: "Sm" },
Element { z: 63, symbol: "Eu" },
Element { z: 64, symbol: "Gd" },
Element { z: 65, symbol: "Tb" },
Element { z: 66, symbol: "Dy" },
Element { z: 67, symbol: "Ho" },
Element { z: 68, symbol: "Er" },
Element { z: 69, symbol: "Tm" },
Element { z: 70, symbol: "Yb" },
Element { z: 71, symbol: "Lu" },
Element { z: 72, symbol: "Hf" },
Element { z: 73, symbol: "Ta" },
Element { z: 74, symbol: "W" },
Element { z: 75, symbol: "Re" },
Element { z: 76, symbol: "Os" },
Element { z: 77, symbol: "Ir" },
Element { z: 78, symbol: "Pt" },
Element { z: 79, symbol: "Au" },
Element { z: 80, symbol: "Hg" },
Element { z: 81, symbol: "Tl" },
Element { z: 82, symbol: "Pb" },
Element { z: 83, symbol: "Bi" },
Element { z: 84, symbol: "Po" },
Element { z: 85, symbol: "At" },
Element { z: 86, symbol: "Rn" },
Element { z: 87, symbol: "Fr" },
Element { z: 88, symbol: "Ra" },
Element { z: 89, symbol: "Ac" },
Element { z: 90, symbol: "Th" },
Element { z: 91, symbol: "Pa" },
Element { z: 92, symbol: "U" },
Element { z: 93, symbol: "Np" },
Element { z: 94, symbol: "Pu" },
Element { z: 95, symbol: "Am" },
Element { z: 96, symbol: "Cm" },
Element { z: 97, symbol: "Bk" },
Element { z: 98, symbol: "Cf" },
Element { z: 99, symbol: "Es" },
Element { z: 100, symbol: "Fm" },
Element { z: 101, symbol: "Md" },
Element { z: 102, symbol: "No" },
Element { z: 103, symbol: "Lr" },
Element { z: 104, symbol: "Rf" },
Element { z: 105, symbol: "Db" },
Element { z: 106, symbol: "Sg" },
Element { z: 107, symbol: "Bh" },
Element { z: 108, symbol: "Hs" },
Element { z: 109, symbol: "Mt" },
Element { z: 110, symbol: "Ds" },
Element { z: 111, symbol: "Rg" },
Element { z: 112, symbol: "Cn" },
Element { z: 113, symbol: "Nh" },
Element { z: 114, symbol: "Fl" },
Element { z: 115, symbol: "Mc" },
Element { z: 116, symbol: "Lv" },
Element { z: 117, symbol: "Ts" },
Element { z: 118, symbol: "Og" },
];

pub fn matches_query(el: &Element, query: &str) -> bool {
    if query.is_empty() {
        return true;
    }
    contains_ignore_ascii_case(el.symbol, query) || contains_ignore_ascii_case(el.name(), query)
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
