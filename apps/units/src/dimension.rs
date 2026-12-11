use alloc::{format, string::String, vec::Vec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dim(pub [i8; 6]);

impl Dim {
    pub const NONE: Self = Self([0, 0, 0, 0, 0, 0]);
    pub const LENGTH: Self = Self([1, 0, 0, 0, 0, 0]);
    pub const MASS: Self = Self([0, 1, 0, 0, 0, 0]);
    pub const TIME: Self = Self([0, 0, 1, 0, 0, 0]);
    pub const CURRENT: Self = Self([0, 0, 0, 1, 0, 0]);
    pub const TEMPERATURE: Self = Self([0, 0, 0, 0, 1, 0]);
    pub const AMOUNT: Self = Self([0, 0, 0, 0, 0, 1]);

    pub fn multiply(self, other: Self) -> Self {
        self.combine(other, i8::saturating_add)
    }

    pub fn divide(self, other: Self) -> Self {
        self.combine(other, i8::saturating_sub)
    }

    pub fn power(self, exponent: i8) -> Self {
        let mut result = [0; 6];
        for (index, value) in self.0.iter().enumerate() {
            result[index] = value.saturating_mul(exponent);
        }
        Self(result)
    }

    fn combine(self, other: Self, operation: fn(i8, i8) -> i8) -> Self {
        let mut result = [0; 6];
        for (index, value) in self.0.iter().enumerate() {
            result[index] = operation(*value, other.0[index]);
        }
        Self(result)
    }

    pub fn si_label(self) -> String {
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

        let symbols = ["m", "kg", "s", "A", "K", "mol"];
        let mut parts = Vec::new();
        for (symbol, exponent) in symbols.iter().zip(self.0) {
            match exponent {
                0 => {}
                1 => parts.push(String::from(*symbol)),
                value => parts.push(format!("{symbol}^{value}")),
            }
        }
        if parts.is_empty() {
            String::from("-")
        } else {
            parts.join(".")
        }
    }

    pub fn name(self, en: bool) -> &'static str {
        let (fr, eng) = match self.0 {
            [0, 0, 0, 0, 0, 0] => ("Sans dimension", "Dimensionless"),
            [1, 0, 0, 0, 0, 0] => ("Longueur", "Length"),
            [2, 0, 0, 0, 0, 0] => ("Surface", "Area"),
            [3, 0, 0, 0, 0, 0] => ("Volume", "Volume"),
            [0, 1, 0, 0, 0, 0] => ("Masse", "Mass"),
            [0, 0, 1, 0, 0, 0] => ("Temps", "Time"),
            [0, 0, -1, 0, 0, 0] => ("Frequence", "Frequency"),
            [1, 0, -1, 0, 0, 0] => ("Vitesse", "Speed"),
            [1, 0, -2, 0, 0, 0] => ("Acceleration", "Acceleration"),
            [1, 1, -2, 0, 0, 0] => ("Force", "Force"),
            [-1, 1, -2, 0, 0, 0] => ("Pression", "Pressure"),
            [2, 1, -2, 0, 0, 0] => ("Energie / Travail", "Energy / Work"),
            [2, 1, -3, 0, 0, 0] => ("Puissance", "Power"),
            [0, 0, 1, 1, 0, 0] => ("Charge electrique", "Electric charge"),
            [2, 1, -3, -1, 0, 0] => ("Tension", "Voltage"),
            [2, 1, -3, -2, 0, 0] => ("Resistance", "Resistance"),
            [0, 0, 0, 0, 1, 0] => ("Temperature", "Temperature"),
            [0, 0, 0, 0, 0, 1] => ("Quantite de matiere", "Amount of substance"),
            [-3, 0, 0, 0, 0, 1] => ("Concentration molaire", "Molar concentration"),
            [-3, 1, 0, 0, 0, 0] => ("Masse volumique", "Density"),
            [0, 1, 0, 0, 0, -1] => ("Masse molaire", "Molar mass"),
            _ => ("Grandeur derivee", "Derived quantity"),
        };
        if en { eng } else { fr }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Quantity {
    pub value: f64,
    pub dimension: Dim,
}
