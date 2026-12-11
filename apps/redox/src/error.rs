#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnalysisError {
    MissingArrow,
    MultipleArrows,
    EmptySide,
    EmptySpecies,
    InvalidFormula,
    InvalidCoefficient,
    InvalidCharge,
    UnclosedGroup,
    UnexpectedGroupEnd,
    UnknownElement,
    NumberTooLarge,
    NoResult,
}
