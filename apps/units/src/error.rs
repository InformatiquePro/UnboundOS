#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvalError {
    EmptyExpression,
    InvalidUnit,
    UnknownUnit,
    UnknownTargetUnit,
    NonComposableTemperature,
    InvalidNumber,
    UnknownCharacter,
    IncompatibleAddition,
    IncompatibleSubtraction,
    IncompatibleAdjacentQuantities,
    DivisionByZero,
    UnclosedParenthesis,
    InvalidExpression,
    UnexpectedSyntax,
    MissingTargetUnit,
    IncompatibleTargetUnit,
    InvalidExponent,
    NonFiniteResult,
}

impl EvalError {
    pub fn message(self, en: bool) -> &'static str {
        if en { self.english() } else { self.french() }
    }

    fn french(self) -> &'static str {
        match self {
            Self::EmptyExpression => "Expression vide",
            Self::InvalidUnit => "Unite invalide",
            Self::UnknownUnit => "Unite inconnue",
            Self::UnknownTargetUnit => "Unite cible inconnue",
            Self::NonComposableTemperature => "Temperature non composable",
            Self::InvalidNumber => "Nombre invalide",
            Self::UnknownCharacter => "Caractere inconnu",
            Self::IncompatibleAddition => "Dimensions incompatibles (+)",
            Self::IncompatibleSubtraction => "Dimensions incompatibles (-)",
            Self::IncompatibleAdjacentQuantities => "Unites juxtaposees incompatibles",
            Self::DivisionByZero => "Division par zero",
            Self::UnclosedParenthesis => "Parenthese non fermee",
            Self::InvalidExpression => "Expression invalide",
            Self::UnexpectedSyntax => "Syntaxe inattendue",
            Self::MissingTargetUnit => "Unite cible manquante",
            Self::IncompatibleTargetUnit => "Unite cible incompatible",
            Self::InvalidExponent => "Exposant invalide",
            Self::NonFiniteResult => "Resultat hors limites",
        }
    }

    fn english(self) -> &'static str {
        match self {
            Self::EmptyExpression => "Empty expression",
            Self::InvalidUnit => "Invalid unit",
            Self::UnknownUnit => "Unknown unit",
            Self::UnknownTargetUnit => "Unknown target unit",
            Self::NonComposableTemperature => "Temperature cannot be compounded",
            Self::InvalidNumber => "Invalid number",
            Self::UnknownCharacter => "Unknown character",
            Self::IncompatibleAddition => "Incompatible dimensions (+)",
            Self::IncompatibleSubtraction => "Incompatible dimensions (-)",
            Self::IncompatibleAdjacentQuantities => "Incompatible adjacent units",
            Self::DivisionByZero => "Division by zero",
            Self::UnclosedParenthesis => "Unclosed parenthesis",
            Self::InvalidExpression => "Invalid expression",
            Self::UnexpectedSyntax => "Unexpected syntax",
            Self::MissingTargetUnit => "Missing target unit",
            Self::IncompatibleTargetUnit => "Incompatible target unit",
            Self::InvalidExponent => "Invalid exponent",
            Self::NonFiniteResult => "Result is out of range",
        }
    }
}
