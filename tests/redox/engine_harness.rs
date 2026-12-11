extern crate alloc;

mod chemistry {
    pub struct Strings {
        pub element_names: [&'static str; 118],
    }

    static STRINGS: Strings = Strings {
        element_names: ["Element"; 118],
    };

    pub fn get() -> &'static Strings {
        &STRINGS
    }
}

#[path = "../../apps/redox/src/model.rs"] mod model;
#[path = "../../apps/redox/src/error.rs"] mod error;
#[path = "../../apps/redox/src/normalize.rs"] mod normalize;
#[path = "../../apps/redox/src/elements.rs"] mod elements;
#[path = "../../apps/redox/src/formula.rs"] mod formula;
#[path = "../../apps/redox/src/equation.rs"] mod equation;
#[path = "../../apps/redox/src/fraction.rs"] mod fraction;
#[path = "../../apps/redox/src/balance.rs"] mod balance;
#[path = "../../apps/redox/src/half_reaction.rs"] mod half_reaction;
#[path = "../../apps/redox/src/analysis.rs"] mod analysis;

use analysis::analyze_equation;
use equation::parse_equation;
use error::AnalysisError;

fn balanced(input: &str) -> String {
    analyze_equation(input)
        .unwrap_or_else(|error| panic!("{input:?}: {error:?}"))
        .balanced_equation
        .unwrap_or_else(|| panic!("no balanced equation for {input:?}"))
}

#[test]
fn balances_common_molecular_equations() {
    let cases = [
        ("C3H8 + O2 -> CO2 + H2O", "C3H8 + 5 O2 -> 3 CO2 + 4 H2O"),
        ("Fe + O2 -> Fe2O3", "4 Fe + 3 O2 -> 2 Fe2O3"),
        ("Al + HCl -> AlCl3 + H2", "2 Al + 6 HCl -> 2 AlCl3 + 3 H2"),
        ("Ca(OH)2 + HCl -> CaCl2 + H2O", "Ca(OH)2 + 2 HCl -> CaCl2 + 2 H2O"),
        (
            "KMnO4 + HCl -> KCl + MnCl2 + H2O + Cl2",
            "2 KMnO4 + 16 HCl -> 2 KCl + 2 MnCl2 + 8 H2O + 5 Cl2",
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(balanced(input), expected, "{input}");
    }
}

#[test]
fn balances_compact_ionic_equations_without_confusing_charge_and_separator() {
    assert_eq!(
        balanced("Fe2++MnO4-+H+->Fe3++Mn2++H2O"),
        "5 Fe2+ + MnO4- + 8 H+ -> 5 Fe3+ + Mn2+ + 4 H2O"
    );
    assert_eq!(
        balanced("Cr2O7^2- + H+ + I- -> Cr3+ + H2O + I2"),
        "Cr2O7^2- + 14 H+ + 6 I- -> 2 Cr3+ + 7 H2O + 3 I2"
    );
}

#[test]
fn accepts_unicode_notation_states_and_square_groups() {
    assert_eq!(
        balanced("Fe²⁺(aq)＋MnO₄⁻(aq)＋H⁺ → Fe³⁺(aq)＋Mn²⁺(aq)＋H₂O(l)"),
        "5 Fe^2+(aq) + MnO4^-(aq) + 8 H^+ -> 5 Fe^3+(aq) + Mn^2+(aq) + 4 H2O(l)"
    );
    assert_eq!(
        balanced("K4[Fe(CN)6] + O2 -> K4[Fe(CN)6] + O2"),
        "K4[Fe(CN)6] + O2 -> K4[Fe(CN)6] + O2"
    );
    assert_eq!(
        balanced("CuSO₄·5H₂O -> CuSO4 + H2O"),
        "CuSO4.5H2O -> CuSO4 + 5 H2O"
    );
}

#[test]
fn parses_ambiguous_charges_by_chemical_convention() {
    let equation = parse_equation("Fe2+ + NH4+ + O2- -> Fe3+ + NH3 + O2").unwrap();
    assert_eq!(equation.lhs[0].charge, 2);
    assert_eq!(equation.lhs[0].atom_count("Fe"), 1);
    assert_eq!(equation.lhs[1].charge, 1);
    assert_eq!(equation.lhs[1].atom_count("H"), 4);
    assert_eq!(equation.lhs[2].charge, -1);
    assert_eq!(equation.lhs[2].atom_count("O"), 2);
}

#[test]
fn finds_spectators_and_balanced_half_equations() {
    let result = analyze_equation("Fe2+ + MnO4- + H+ -> Fe3+ + Mn2+ + H2O").unwrap();
    assert!(result.pairs.iter().any(|pair| pair.equation == "Fe2+ = Fe3+ + e-"));
    assert!(result.pairs.iter().any(|pair| {
        pair.equation == "MnO4- + 8 H+ + 5 e- = Mn2+ + 4 H2O"
    }));

    let spectators = analyze_equation("Na+ + Cl- -> Na+ + Cl-").unwrap();
    assert_eq!(spectators.spectators, ["Na+", "Cl-"]);
}

#[test]
fn rejects_malformed_or_unsafe_inputs_precisely() {
    let cases = [
        ("H2 + O2", AnalysisError::MissingArrow),
        ("H2 -> O2 -> H2O", AnalysisError::MultipleArrows),
        ("H2 ->", AnalysisError::EmptySide),
        ("H2 + + O2 -> H2O", AnalysisError::EmptySpecies),
        ("0 H2 + O2 -> H2O", AnalysisError::InvalidCoefficient),
        ("H0 + O2 -> H2O", AnalysisError::InvalidFormula),
        ("Ca(OH2 + HCl -> CaCl2", AnalysisError::UnclosedGroup),
        ("Ca)OH( + HCl -> CaCl2", AnalysisError::UnexpectedGroupEnd),
        ("Xx2 + O2 -> XxO2", AnalysisError::UnknownElement),
        ("Fe^0+ -> Fe+", AnalysisError::InvalidCharge),
        ("H42949672960 -> H2", AnalysisError::NumberTooLarge),
    ];
    for (input, expected) in cases {
        assert_eq!(analyze_equation(input).unwrap_err(), expected, "{input}");
    }
}
