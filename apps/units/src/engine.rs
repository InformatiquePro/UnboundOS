use alloc::{format, string::String, vec, vec::Vec};

/// Exposants des 6 dimensions SI de base : [L (m), M (kg), T (s), I (A), Theta (K), N (mol)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dim(pub [i8; 6]);

impl Dim {
    pub const NONE: Self = Self([0, 0, 0, 0, 0, 0]);
    pub const L: Self = Self([1, 0, 0, 0, 0, 0]);
    pub const M: Self = Self([0, 1, 0, 0, 0, 0]);
    pub const T: Self = Self([0, 0, 1, 0, 0, 0]);
    pub const I: Self = Self([0, 0, 0, 1, 0, 0]);
    pub const THETA: Self = Self([0, 0, 0, 0, 1, 0]);
    pub const N: Self = Self([0, 0, 0, 0, 0, 1]);

    pub fn mul(self, rhs: Self) -> Self {
        let mut out = [0i8; 6];
        for i in 0..6 {
            out[i] = self.0[i].saturating_add(rhs.0[i]);
        }
        Self(out)
    }

    pub fn div(self, rhs: Self) -> Self {
        let mut out = [0i8; 6];
        for i in 0..6 {
            out[i] = self.0[i].saturating_sub(rhs.0[i]);
        }
        Self(out)
    }

    pub fn pow(self, exp: i8) -> Self {
        let mut out = [0i8; 6];
        for i in 0..6 {
            out[i] = self.0[i].saturating_mul(exp);
        }
        Self(out)
    }

    pub fn si_label(&self) -> String {
        match self.0 {
            [1, 1, -2, 0, 0, 0] => return String::from("N (kg.m.s^-2)"),
            [-1, 1, -2, 0, 0, 0] => return String::from("Pa (kg.m^-1.s^-2)"),
            [2, 1, -2, 0, 0, 0] => return String::from("J (kg.m^2.s^-2)"),
            [2, 1, -3, 0, 0, 0] => return String::from("W (J.s^-1)"),
            [0, 0, -1, 0, 0, 0] => return String::from("Hz (s^-1)"),
            [2, 1, -3, -1, 0, 0] => return String::from("V"),
            [2, 1, -3, -2, 0, 0] => return String::from("Ohm"),
            [0, 0, 1, 1, 0, 0] => return String::from("C"),
            _ => {}
        }
        const SYMS: [&str; 6] = ["m", "kg", "s", "A", "K", "mol"];
        let mut parts = Vec::new();
        for (i, &e) in self.0.iter().enumerate() {
            if e == 1 {
                parts.push(String::from(SYMS[i]));
            } else if e != 0 {
                parts.push(format!("{}^{}", SYMS[i], e));
            }
        }
        if parts.is_empty() {
            String::from("-")
        } else {
            parts.join(".")
        }
    }

    pub fn name(&self, en: bool) -> &'static str {
        match self.0 {
            [0, 0, 0, 0, 0, 0] => if en { "Dimensionless" } else { "Sans dimension" },
            [1, 0, 0, 0, 0, 0] => if en { "Length" } else { "Longueur" },
            [2, 0, 0, 0, 0, 0] => if en { "Area" } else { "Surface" },
            [3, 0, 0, 0, 0, 0] => if en { "Volume" } else { "Volume" },
            [0, 1, 0, 0, 0, 0] => if en { "Mass" } else { "Masse" },
            [0, 0, 1, 0, 0, 0] => if en { "Time" } else { "Temps" },
            [0, 0, -1, 0, 0, 0] => if en { "Frequency" } else { "Frequence" },
            [1, 0, -1, 0, 0, 0] => if en { "Speed" } else { "Vitesse" },
            [1, 0, -2, 0, 0, 0] => if en { "Acceleration" } else { "Acceleration" },
            [1, 1, -2, 0, 0, 0] => if en { "Force" } else { "Force" },
            [-1, 1, -2, 0, 0, 0] => if en { "Pressure" } else { "Pression" },
            [2, 1, -2, 0, 0, 0] => if en { "Energy / Work" } else { "Energie / Travail" },
            [2, 1, -3, 0, 0, 0] => if en { "Power" } else { "Puissance" },
            [0, 0, 1, 1, 0, 0] => if en { "Electric charge" } else { "Charge electrique" },
            [2, 1, -3, -1, 0, 0] => if en { "Voltage" } else { "Tension" },
            [2, 1, -3, -2, 0, 0] => if en { "Resistance" } else { "Resistance" },
            [0, 0, 0, 0, 1, 0] => if en { "Temperature" } else { "Temperature" },
            [0, 0, 0, 0, 0, 1] => if en { "Amount of substance" } else { "Quantite de matiere" },
            [-3, 0, 0, 0, 0, 1] => if en { "Molar concentration" } else { "Concentration molaire" },
            [-3, 1, 0, 0, 0, 0] => if en { "Density" } else { "Masse volumique" },
            [0, 1, 0, 0, 0, -1] => if en { "Molar mass" } else { "Masse molaire" },
            _ => if en { "Derived quantity" } else { "Grandeur derivee" },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quantity {
    pub val: f64, // Valeur en unites SI de base
    pub dim: Dim,
}

#[derive(Clone, Debug)]
pub struct ConversionItem {
    pub unit_label: String,
    pub formatted_val: String,
}

#[derive(Clone, Debug)]
pub struct EvalOutput {
    pub dim_name: &'static str,
    pub si_unit: String,
    pub si_value: String,
    pub explicit_target: Option<ConversionItem>,
    pub input_unit_suggestions: Vec<ConversionItem>,
    pub suggestions: Vec<ConversionItem>,
}

struct UnitDef {
    sym: &'static str,
    factor: f64,
    offset: f64,
    dim: Dim,
    allow_prefix: bool,
}

const UNITS: &[UnitDef] = &[
    // Longueur
    UnitDef { sym: "m", factor: 1.0, offset: 0.0, dim: Dim::L, allow_prefix: true },
UnitDef { sym: "in", factor: 0.0254, offset: 0.0, dim: Dim::L, allow_prefix: false },
UnitDef { sym: "ft", factor: 0.3048, offset: 0.0, dim: Dim::L, allow_prefix: false },
UnitDef { sym: "yd", factor: 0.9144, offset: 0.0, dim: Dim::L, allow_prefix: false },
UnitDef { sym: "mi", factor: 1609.344, offset: 0.0, dim: Dim::L, allow_prefix: false },
UnitDef { sym: "au", factor: 1.495978707e11, offset: 0.0, dim: Dim::L, allow_prefix: false },
UnitDef { sym: "ly", factor: 9.46073047258e15, offset: 0.0, dim: Dim::L, allow_prefix: false },
// Surface
UnitDef { sym: "ha", factor: 10_000.0, offset: 0.0, dim: Dim([2, 0, 0, 0, 0, 0]), allow_prefix: false },
// Volume
UnitDef { sym: "L", factor: 1e-3, offset: 0.0, dim: Dim([3, 0, 0, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "l", factor: 1e-3, offset: 0.0, dim: Dim([3, 0, 0, 0, 0, 0]), allow_prefix: true },
// Masse
UnitDef { sym: "g", factor: 1e-3, offset: 0.0, dim: Dim::M, allow_prefix: true },
UnitDef { sym: "t", factor: 1000.0, offset: 0.0, dim: Dim::M, allow_prefix: false },
UnitDef { sym: "lb", factor: 0.45359237, offset: 0.0, dim: Dim::M, allow_prefix: false },
UnitDef { sym: "oz", factor: 0.028349523125, offset: 0.0, dim: Dim::M, allow_prefix: false },
UnitDef { sym: "u", factor: 1.6605390666e-27, offset: 0.0, dim: Dim::M, allow_prefix: false },
// Temps
UnitDef { sym: "s", factor: 1.0, offset: 0.0, dim: Dim::T, allow_prefix: true },
UnitDef { sym: "min", factor: 60.0, offset: 0.0, dim: Dim::T, allow_prefix: false },
UnitDef { sym: "h", factor: 3600.0, offset: 0.0, dim: Dim::T, allow_prefix: false },
UnitDef { sym: "d", factor: 86400.0, offset: 0.0, dim: Dim::T, allow_prefix: false },
UnitDef { sym: "j", factor: 86400.0, offset: 0.0, dim: Dim::T, allow_prefix: false },
// Frequence
UnitDef { sym: "Hz", factor: 1.0, offset: 0.0, dim: Dim([0, 0, -1, 0, 0, 0]), allow_prefix: true },
// Force
UnitDef { sym: "N", factor: 1.0, offset: 0.0, dim: Dim([1, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "dyn", factor: 1e-5, offset: 0.0, dim: Dim([1, 1, -2, 0, 0, 0]), allow_prefix: false },
// Pression
UnitDef { sym: "Pa", factor: 1.0, offset: 0.0, dim: Dim([-1, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "bar", factor: 1e5, offset: 0.0, dim: Dim([-1, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "atm", factor: 101325.0, offset: 0.0, dim: Dim([-1, 1, -2, 0, 0, 0]), allow_prefix: false },
UnitDef { sym: "mmHg", factor: 133.322387415, offset: 0.0, dim: Dim([-1, 1, -2, 0, 0, 0]), allow_prefix: false },
// Energie
UnitDef { sym: "J", factor: 1.0, offset: 0.0, dim: Dim([2, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "cal", factor: 4.184, offset: 0.0, dim: Dim([2, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "Wh", factor: 3600.0, offset: 0.0, dim: Dim([2, 1, -2, 0, 0, 0]), allow_prefix: true },
UnitDef { sym: "eV", factor: 1.602176634e-19, offset: 0.0, dim: Dim([2, 1, -2, 0, 0, 0]), allow_prefix: true },
// Puissance
UnitDef { sym: "W", factor: 1.0, offset: 0.0, dim: Dim([2, 1, -3, 0, 0, 0]), allow_prefix: true },
// Electricite
UnitDef { sym: "A", factor: 1.0, offset: 0.0, dim: Dim::I, allow_prefix: true },
UnitDef { sym: "C", factor: 1.0, offset: 0.0, dim: Dim([0, 0, 1, 1, 0, 0]), allow_prefix: true },
UnitDef { sym: "V", factor: 1.0, offset: 0.0, dim: Dim([2, 1, -3, -1, 0, 0]), allow_prefix: true },
UnitDef { sym: "Ohm", factor: 1.0, offset: 0.0, dim: Dim([2, 1, -3, -2, 0, 0]), allow_prefix: true },
// Temperature
UnitDef { sym: "K", factor: 1.0, offset: 0.0, dim: Dim::THETA, allow_prefix: false },
UnitDef { sym: "degC", factor: 1.0, offset: 273.15, dim: Dim::THETA, allow_prefix: false },
UnitDef { sym: "degF", factor: 5.0 / 9.0, offset: 255.37222222222223, dim: Dim::THETA, allow_prefix: false },
// Quantite de matiere & Chimie
UnitDef { sym: "mol", factor: 1.0, offset: 0.0, dim: Dim::N, allow_prefix: true },
UnitDef { sym: "M", factor: 1000.0, offset: 0.0, dim: Dim([-3, 0, 0, 0, 0, 1]), allow_prefix: true },
];

const PREFIXES: &[(&str, f64)] = &[
    ("G", 1e9),
    ("M", 1e6),
    ("k", 1e3),
    ("h", 1e2),
    ("da", 1e1),
    ("d", 1e-1),
    ("c", 1e-2),
    ("m", 1e-3),
    ("u", 1e-6),
    ("n", 1e-9),
    ("p", 1e-12),
];

fn lookup_single_unit(name: &str) -> Option<(f64, f64, Dim)> {
    for u in UNITS {
        if u.sym == name {
            return Some((u.factor, u.offset, u.dim));
        }
    }
    for &(p_sym, p_mult) in PREFIXES {
        if let Some(rest) = name.strip_prefix(p_sym) {
            if rest.is_empty() {
                continue;
            }
            for u in UNITS {
                if u.allow_prefix && u.sym == rest && u.offset == 0.0 {
                    return Some((u.factor * p_mult, 0.0, u.dim));
                }
            }
        }
    }
    None
}

/// Analyse une unite composee comme "mol.L-1", "km/h", "m.s^-2", "cm3"
pub fn parse_unit_expr(raw: &str) -> Result<(f64, f64, Dim), &'static str> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok((1.0, 0.0, Dim::NONE));
    }

    if let Some((fac, off, dim)) = lookup_single_unit(s) {
        if off != 0.0 {
            return Ok((fac, off, dim));
        }
    }

    let mut total_factor = 1.0;
    let mut total_dim = Dim::NONE;
    let mut in_denom = false;

    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'.' || bytes[i] == b'*') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'/' {
            in_denom = true;
            i += 1;
            continue;
        }

        let start = i;
        while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        if start == i {
            return Err("Unite invalide");
        }
        let sym = &s[start..i];
        let (fac, off, dim) = lookup_single_unit(sym).ok_or("Unite inconnue")?;
        if off != 0.0 {
            return Err("Temperature non composable");
        }

        if i < bytes.len() && bytes[i] == b'^' {
            i += 1;
        }
        let mut exp_sign = 1i8;
        if i < bytes.len() && bytes[i] == b'-' {
            exp_sign = -1;
            i += 1;
        } else if i < bytes.len() && bytes[i] == b'+' {
            i += 1;
        }
        let mut exp_mag = 0i8;
        let mut has_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_mag = exp_mag
            .saturating_mul(10)
            .saturating_add((bytes[i] - b'0') as i8);
            has_digits = true;
            i += 1;
        }
        let mut exp = if has_digits { exp_sign * exp_mag } else { 1 };
        if in_denom {
            exp = -exp;
        }

        total_factor *= powi_f64(fac, exp);
        if exp >= 0 {
            total_dim = total_dim.mul(dim.pow(exp));
        } else {
            total_dim = total_dim.div(dim.pow(-exp));
        }
    }

    Ok((total_factor, 0.0, total_dim))
}

fn powi_f64(base: f64, exp: i8) -> f64 {
    let mut res = 1.0;
    let n = exp.unsigned_abs();
    for _ in 0..n {
        res *= base;
    }
    if exp < 0 { 1.0 / res } else { res }
}

// --- Lexer & Parseur d'expressions arithmetiques avec unites ---

#[derive(Clone, Debug)]
enum Tok {
    Num(f64),
    Unit(String),
    Plus,
    Minus,
    Star,
    Slash,
    LParen,
    RParen,
}

fn tokenize(expr: &str) -> Result<Vec<Tok>, &'static str> {
    let mut out = Vec::new();
    let b = expr.as_bytes();
    let mut i = 0;

    while i < b.len() {
        if b[i] == b' ' {
            i += 1;
            continue;
        }
        match b[i] {
            b'+' => {
                out.push(Tok::Plus);
                i += 1;
            }
            b'-' => {
                out.push(Tok::Minus);
                i += 1;
            }
            b'*' => {
                out.push(Tok::Star);
                i += 1;
            }
            b'/' => {
                out.push(Tok::Slash);
                i += 1;
            }
            b'(' => {
                out.push(Tok::LParen);
                i += 1;
            }
            b')' => {
                out.push(Tok::RParen);
                i += 1;
            }
            c if c.is_ascii_digit() || c == b'.' => {
                let start = i;
                while i < b.len() && (b[i].is_ascii_digit() || b[i] == b'.') {
                    i += 1;
                }
                if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
                    if i + 1 < b.len()
                        && (b[i + 1].is_ascii_digit() || b[i + 1] == b'+' || b[i + 1] == b'-')
                        {
                            i += 1;
                            if b[i] == b'+' || b[i] == b'-' {
                                i += 1;
                            }
                            while i < b.len() && b[i].is_ascii_digit() {
                                i += 1;
                            }
                        }
                }
                let val: f64 = expr[start..i].parse().map_err(|_| "Nombre invalide")?;
                out.push(Tok::Num(val));
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                while i < b.len() {
                    let ch = b[i];
                    if ch.is_ascii_alphabetic() || ch == b'.' || ch == b'^' {
                        i += 1;
                    } else if ch == b'/' {
                        if i + 1 < b.len() && b[i + 1].is_ascii_alphabetic() {
                            i += 1;
                        } else {
                            break;
                        }
                    } else if ch == b'-' {
                        // Signe d'exposant negatif uniquement apres une lettre ou '^' (ex: L-1 ou s^-2)
                        let prev = b[i - 1];
                        if (prev.is_ascii_alphabetic() || prev == b'^')
                            && i + 1 < b.len()
                            && b[i + 1].is_ascii_digit()
                            {
                                i += 1;
                            } else {
                                break;
                            }
                    } else if ch == b'+' {
                        // '+' autorise dans une unite uniquement juste apres '^' (ex: m^+2), sinon c'est une addition !
                        if b[i - 1] == b'^' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
                            i += 1;
                        } else {
                            break;
                        }
                    } else if ch.is_ascii_digit() {
                        let prev = b[i - 1];
                        if prev.is_ascii_alphabetic()
                            || prev == b'-'
                            || prev == b'+'
                            || prev == b'^'
                            || prev.is_ascii_digit()
                            {
                                i += 1;
                            } else {
                                break;
                            }
                    } else {
                        break;
                    }
                }
                out.push(Tok::Unit(String::from(&expr[start..i])));
            }
            _ => return Err("Caractere inconnu"),
        }
    }
    Ok(out)
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn parse_expr(&mut self) -> Result<Quantity, &'static str> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Plus => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    if left.dim != right.dim {
                        return Err("Dimensions incompatibles (+)");
                    }
                    left.val += right.val;
                }
                Tok::Minus => {
                    self.pos += 1;
                    let right = self.parse_term()?;
                    if left.dim != right.dim {
                        return Err("Dimensions incompatibles (-)");
                    }
                    left.val -= right.val;
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Quantity, &'static str> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Tok::Star => {
                    self.pos += 1;
                    let right = self.parse_unary()?;
                    left = Quantity {
                        val: left.val * right.val,
                        dim: left.dim.mul(right.dim),
                    };
                }
                Tok::Slash => {
                    self.pos += 1;
                    let right = self.parse_unary()?;
                    if right.val == 0.0 {
                        return Err("Division par zero");
                    }
                    left = Quantity {
                        val: left.val / right.val,
                        dim: left.dim.div(right.dim),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Quantity, &'static str> {
        if let Some(Tok::Minus) = self.peek() {
            self.pos += 1;
            let mut q = self.parse_primary()?;
            q.val = -q.val;
            return Ok(q);
        }
        if let Some(Tok::Plus) = self.peek() {
            self.pos += 1;
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Quantity, &'static str> {
        match self.peek().cloned() {
            Some(Tok::Num(n)) => {
                self.pos += 1;
                if let Some(Tok::Unit(u_str)) = self.peek().cloned() {
                    self.pos += 1;
                    let (fac, off, dim) = parse_unit_expr(&u_str)?;
                    let si_val = if off != 0.0 { n * fac + off } else { n * fac };
                    Ok(Quantity { val: si_val, dim })
                } else {
                    Ok(Quantity {
                        val: n,
                        dim: Dim::NONE,
                    })
                }
            }
            Some(Tok::Unit(u_str)) => {
                self.pos += 1;
                let (fac, off, dim) = parse_unit_expr(&u_str)?;
                let si_val = if off != 0.0 { fac + off } else { fac };
                Ok(Quantity { val: si_val, dim })
            }
            Some(Tok::LParen) => {
                self.pos += 1;
                let inner = self.parse_expr()?;
                match self.peek() {
                    Some(Tok::RParen) => {
                        self.pos += 1;
                        if let Some(Tok::Unit(u_str)) = self.peek().cloned() {
                            self.pos += 1;
                            let (fac, off, dim) = parse_unit_expr(&u_str)?;
                            if off != 0.0 {
                                return Err("Temperature non composable");
                            }
                            Ok(Quantity {
                                val: inner.val * fac,
                                dim: inner.dim.mul(dim),
                            })
                        } else {
                            Ok(inner)
                        }
                    }
                    _ => Err("Parenthese non fermee"),
                }
            }
            _ => Err("Expression invalide"),
        }
    }
}

pub fn evaluate(input: &str, en: bool) -> Result<EvalOutput, &'static str> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("Expression vide");
    }

    let split = if let Some(pos) = trimmed.find("->") {
        Some((&trimmed[..pos], trimmed[pos + 2..].trim()))
    } else {
        [" in ", " en "].into_iter().find_map(|word| {
            let pos = trimmed.find(word)?;
            let expr = trimmed[..pos].trim();
            let target = trimmed[pos + word.len()..].trim();
            let expression_ok = tokenize(expr).is_ok_and(|tokens| !tokens.is_empty());
            let target_ok = !target.is_empty() && parse_unit_expr(target).is_ok();
            (expression_ok && target_ok).then_some((expr, target))
        })
    };
    let (expr_part, target_part) = match split {
        Some((expr, target)) => (expr, Some(target)),
        None => (trimmed, None),
    };

    let toks = tokenize(expr_part)?;
    if toks.is_empty() {
        return Err("Expression vide");
    }
    let mut parser = Parser { toks: &toks, pos: 0 };
    let qty = parser.parse_expr()?;
    if parser.pos < toks.len() {
        return Err("Syntaxe inattendue");
    }

    let explicit_target = if let Some(t_str) = target_part {
        if t_str.is_empty() {
            None
        } else {
            let (fac, off, t_dim) = parse_unit_expr(t_str)?;
            if t_dim != qty.dim {
                return Err("Unite cible incompatible");
            }
            let converted = if off != 0.0 {
                (qty.val - off) / fac
            } else {
                qty.val / fac
            };
            Some(ConversionItem {
                unit_label: String::from(t_str),
                 formatted_val: format_f64(converted),
            })
        }
    } else {
        None
    };

    // Suggestions prioritaires a partir des unites presentes dans l'expression (ex: "48m + 8km" -> m et km)
    let mut input_unit_suggestions = Vec::new();
    let mut seen_units: Vec<String> = Vec::new();
    for tok in &toks {
        if let Tok::Unit(u_str) = tok {
            if seen_units.iter().any(|s| s == u_str) {
                continue;
            }
            if let Ok((fac, off, u_dim)) = parse_unit_expr(u_str) {
                if u_dim == qty.dim {
                    seen_units.push(u_str.clone());
                    let v = if off != 0.0 {
                        (qty.val - off) / fac
                    } else {
                        qty.val / fac
                    };
                    input_unit_suggestions.push(ConversionItem {
                        unit_label: u_str.clone(),
                                                formatted_val: format_f64(v),
                    });
                }
            }
        }
    }

    let suggestions = build_suggestions(qty, &seen_units);

    Ok(EvalOutput {
        dim_name: qty.dim.name(en),
       si_unit: qty.dim.si_label(),
       si_value: format_f64(qty.val),
       explicit_target,
       input_unit_suggestions,
       suggestions,
    })
}

fn build_suggestions(qty: Quantity, already_shown: &[String]) -> Vec<ConversionItem> {
    let candidates: &[&str] = match qty.dim.0 {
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

    let mut out = Vec::new();
    for &u in candidates {
        if already_shown.iter().any(|s| s == u) {
            continue;
        }
        if let Ok((fac, off, _)) = parse_unit_expr(u) {
            let v = if off != 0.0 {
                (qty.val - off) / fac
            } else {
                qty.val / fac
            };
            out.push(ConversionItem {
                unit_label: String::from(u),
                     formatted_val: format_f64(v),
            });
        }
    }
    out
}

/// Formatage propre sans dependance std
pub fn format_f64(x: f64) -> String {
    if x.is_nan() {
        return String::from("NaN");
    }
    if x.is_infinite() {
        return String::from(if x > 0.0 { "inf" } else { "-inf" });
    }
    if x == 0.0 {
        return String::from("0");
    }

    let sign = if x < 0.0 { "-" } else { "" };
    let mut v = x.abs();

    if v >= 1e7 || v < 1e-4 {
        let mut exp: i32 = 0;
        while v >= 10.0 {
            v /= 10.0;
            exp += 1;
        }
        while v < 1.0 {
            v *= 10.0;
            exp -= 1;
        }
        let scaled = (v * 10000.0 + 0.5) as u64;
        let int_part = scaled / 10000;
        let frac_part = scaled % 10000;
        let frac_str = trim_zeros(frac_part, 4);
        if frac_str.is_empty() {
            return format!("{}{}e{}", sign, int_part, exp);
        } else {
            return format!("{}{}.{}e{}", sign, int_part, frac_str, exp);
        }
    }

    let scaled = (v * 1_000_000.0 + 0.5) as u64;
    let int_part = scaled / 1_000_000;
    let frac_part = scaled % 1_000_000;
    let frac_str = trim_zeros(frac_part, 6);
    if frac_str.is_empty() {
        format!("{}{}", sign, int_part)
    } else {
        format!("{}{}.{}", sign, int_part, frac_str)
    }
}

fn trim_zeros(mut val: u64, width: usize) -> String {
    if val == 0 {
        return String::new();
    }
    let mut buf = vec![b'0'; width];
    for i in (0..width).rev() {
        buf[i] = b'0' + (val % 10) as u8;
        val /= 10;
    }
    while buf.last() == Some(&b'0') {
        buf.pop();
    }
    String::from_utf8(buf).unwrap_or_default()
}
