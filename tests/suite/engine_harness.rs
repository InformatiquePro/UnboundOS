extern crate alloc;

mod constants {
    pub(crate) const NAMES: [&str; 4] = ["U", "V", "W", "X"];
}

mod model {
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(crate) enum SequenceKind {
        Explicit,
        Recursive1,
        Recursive2,
    }
}

#[path = "../../apps/suite/src/graph_math.rs"]
mod graph_math;
#[path = "../../apps/suite/src/numbers.rs"]
mod numbers;
#[path = "../../apps/suite/src/sequence_math.rs"]
mod sequence_math;
#[path = "../../apps/suite/src/sequence_names.rs"]
mod sequence_names;

use graph_math::{ceil_i32, floor_i32, nice_step, x_to_pixel, y_to_pixel};
use model::SequenceKind;
use numbers::{format_number, parse_integer, parse_number};
use sequence_math::{recursive_1, recursive_2};
use sequence_names::{default_expression, initial_label, normalize_expression, rename_expression};

fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-12 * (1.0 + expected.abs());
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

#[test]
fn parses_real_user_number_formats() {
    let cases = [
        ("0", 0.0),
        ("-12.5", -12.5),
        ("+12,5", 12.5),
        (".25", 0.25),
        ("5.", 5.0),
        ("1e3", 1000.0),
        ("-2,5E-4", -0.00025),
        ("  6.02e2  ", 602.0),
    ];
    for (input, expected) in cases {
        assert_close(parse_number(input).unwrap(), expected);
    }
}

#[test]
fn rejects_malformed_and_non_finite_numbers() {
    for input in [
        "", "+", "-", ".", ",", "1,2.3", "1e", "e3", "1e309", "1 2", "NaN", "inf",
    ] {
        assert_eq!(parse_number(input), None, "{input:?}");
    }
    assert_eq!(parse_integer("-2147483648"), Some(i32::MIN));
    assert_eq!(parse_integer("2147483648"), None);
}

#[test]
fn formats_regular_small_and_large_values_readably() {
    let cases = [
        (0.0, "0"),
        (-0.0, "0"),
        (12.5, "12.5"),
        (0.0001, "0.0001"),
        (0.00001, "1e-5"),
        (1_000_000_000.0, "1e9"),
    ];
    for (input, expected) in cases {
        assert_eq!(format_number(input), expected, "{input}");
    }
    assert_ne!(format_number(0.0001), format_number(0.0002));
    assert_eq!(format_number(f64::INFINITY), "-");
}

#[test]
fn first_order_recurrence_uses_the_equation_index() {
    let values: Vec<f64> = (0..5)
        .map(|n| {
            recursive_1(1.0, n, |current, equation_n| {
                current + f64::from(equation_n)
            })
        })
        .collect();
    assert_eq!(values, [1.0, 1.0, 2.0, 4.0, 7.0]);
    assert!(recursive_1(1.0, -1, |current, _| current).is_nan());
}

#[test]
fn first_order_constant_and_geometric_sequences_are_correct() {
    assert_eq!(recursive_1(3.0, 5, |current, _| current), 3.0);
    assert_eq!(recursive_1(2.0, 4, |current, _| current * 3.0), 162.0);
}

#[test]
fn second_order_recurrence_uses_both_terms_and_equation_index() {
    let fibonacci: Vec<f64> = (0..7)
        .map(|n| recursive_2([1.0, 1.0], n, |current, previous, _| current + previous))
        .collect();
    assert_eq!(fibonacci, [1.0, 1.0, 2.0, 3.0, 5.0, 8.0, 13.0]);

    let indexed: Vec<f64> = (0..5)
        .map(|n| {
            recursive_2([1.0, 1.0], n, |current, previous, equation_n| {
                current + previous + f64::from(equation_n)
            })
        })
        .collect();
    assert_eq!(indexed, [1.0, 1.0, 3.0, 6.0, 12.0]);
    assert!(recursive_2([1.0, 1.0], -1, |current, _, _| current).is_nan());
}

#[test]
fn each_recursive_default_uses_its_own_name() {
    assert_eq!(default_expression(0, SequenceKind::Recursive1), "Un");
    assert_eq!(default_expression(1, SequenceKind::Recursive1), "Vn");
    assert_eq!(default_expression(2, SequenceKind::Recursive2), "Wn+Wnm1");
    assert_eq!(default_expression(3, SequenceKind::Recursive2), "Xn+Xnm1");
    assert_eq!(default_expression(0, SequenceKind::Explicit), "");
}

#[test]
fn names_are_normalized_and_renamed_after_deletion() {
    assert_eq!(normalize_expression(1, "Vn+2*Vnm1+n"), "u_n+2*u_nm1+n");
    assert_eq!(rename_expression("Wn+Wnm1+n", 2, 1), "Vn+Vnm1+n");
    assert_eq!(
        normalize_expression(1, &rename_expression("Wn+Wnm1", 2, 1)),
        "u_n+u_nm1"
    );
    assert_eq!(initial_label(0, 0), "U₀");
    assert_eq!(initial_label(3, 1), "X₁");
}

#[test]
fn graph_helpers_handle_negative_ranges_and_nice_steps() {
    assert_eq!(floor_i32(-1.2), -2);
    assert_eq!(ceil_i32(-1.2), -1);
    assert_eq!(nice_step(0.21), 0.5);
    assert_eq!(nice_step(21.0), 50.0);
    assert_eq!(nice_step(f64::NAN), 1.0);
    assert_eq!(x_to_pixel(5.0, 0.0, 10.0, 300), 150);
    assert_eq!(y_to_pixel(0.0, -5.0, 5.0, 150), 75);
    assert_eq!(nice_step(f64::from_bits(1)), f64::from_bits(1));
    assert_eq!(nice_step(f64::MAX), f64::MAX);
    assert_eq!(x_to_pixel(1.0, 1.0, 1.0, 300), 0);
    assert_eq!(y_to_pixel(f64::NAN, -1.0, 1.0, 150), 0);
}
