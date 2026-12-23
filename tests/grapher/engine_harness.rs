extern crate alloc;

mod constants {
    pub(crate) const TABLE_MAX_ROWS: usize = 1000;
}

#[path = "../../apps/grapher/src/formula.rs"]
mod formula;
#[path = "../../apps/grapher/src/graph_math.rs"]
mod graph_math;
#[path = "../../apps/grapher/src/numbers.rs"]
mod numbers;

use formula::exponent_flags;
use graph_math::{nice_step, segment_is_continuous, x_to_pixel, y_to_pixel};
use numbers::{format_number, normalize_domain, normalize_values, parse_number, table_row_count};

fn assert_close(actual: f64, expected: f64) {
    let tolerance = 1e-12 * (1.0 + expected.abs());
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}

#[test]
fn parses_user_number_formats() {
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
fn rejects_malformed_or_non_finite_numbers() {
    for input in [
        "", "+", ".", "1,2.3", "1e", "e3", "1e309", "1 2", "NaN", "inf",
    ] {
        assert_eq!(parse_number(input), None, "{input:?}");
    }
}

#[test]
fn formats_small_large_and_regular_values_without_losing_information() {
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
fn table_rows_are_inclusive_stable_and_bounded() {
    assert_eq!(table_row_count(0.0, 0.3, 0.1), 4);
    assert_eq!(table_row_count(-5.0, 5.0, 1.0), 11);
    assert_eq!(table_row_count(0.0, 0.25, 0.1), 3);
    assert_eq!(table_row_count(5.0, -5.0, 1.0), 1);
    assert_eq!(table_row_count(0.0, 5.0, 0.0), 1);
    assert_eq!(table_row_count(0.0, 1e308, 1e-308), 1000);
    assert_eq!(table_row_count(0.0, 1e9, 1e-9), 1000);
}

#[test]
fn settings_normalization_repairs_user_edge_cases() {
    let mut values = [5.0, -5.0, -1.0];
    normalize_values(&mut values);
    assert_eq!(values, [-5.0, 5.0, 1.0]);

    let mut equal = [2.0, 2.0, 0.5];
    normalize_values(&mut equal);
    assert_eq!(equal, [2.0, 3.0, 0.5]);

    let mut domain = Some((4.0, -2.0));
    normalize_domain(&mut domain);
    assert_eq!(domain, Some((-2.0, 4.0)));
    let mut invalid = Some((f64::NAN, 1.0));
    normalize_domain(&mut invalid);
    assert_eq!(invalid, None);
}

#[test]
fn explicit_powers_are_recognized_for_classification() {
    assert_eq!(exponent_flags("x^2"), (false, false));
    assert_eq!(exponent_flags("x^4 + 1"), (true, false));
    assert_eq!(exponent_flags("x^(-2)"), (false, true));
    assert_eq!(exponent_flags("x^-12"), (false, true));
    assert_eq!(exponent_flags("x^(+7)"), (true, false));
}

#[test]
fn graph_grid_uses_nice_steps_and_consistent_coordinates() {
    assert_close(nice_step(1.1), 2.0);
    assert_close(nice_step(2.1), 5.0);
    assert_close(nice_step(0.03), 0.05);
    assert_close(nice_step(f64::NAN), 1.0);
    assert_eq!(x_to_pixel(-5.0, -5.0, 5.0, 300), 0);
    assert_eq!(x_to_pixel(0.0, -5.0, 5.0, 300), 150);
    assert_eq!(x_to_pixel(5.0, -5.0, 5.0, 300), 300);
    assert_eq!(y_to_pixel(2.5, -2.5, 2.5, 150), 0);
    assert_eq!(y_to_pixel(0.0, -2.5, 2.5, 150), 75);
    assert_eq!(nice_step(f64::from_bits(1)), f64::from_bits(1));
    assert_eq!(nice_step(f64::MAX), f64::MAX);
    assert_eq!(x_to_pixel(1.0, 1.0, 1.0, 300), 0);
    assert_eq!(y_to_pixel(f64::NAN, -1.0, 1.0, 150), 0);
}

#[test]
fn normalization_keeps_extreme_equal_bounds_distinct_and_finite() {
    let mut values = [f64::MAX, f64::MAX, 1.0];
    normalize_values(&mut values);
    assert!(values[0].is_finite() && values[1].is_finite());
    assert!(values[0] < values[1]);

    let mut domain = Some((f64::MAX, f64::MAX));
    normalize_domain(&mut domain);
    let (min, max) = domain.unwrap();
    assert!(min.is_finite() && max.is_finite() && min < max);
}

#[test]
fn graph_does_not_join_discontinuous_samples() {
    assert!(segment_is_continuous(1.0, 1.5, 2.0, 5.0));
    assert!(!segment_is_continuous(1.0, f64::INFINITY, -1.0, 5.0));
    assert!(!segment_is_continuous(1.0, 100.0, -1.0, 5.0));
    assert!(!segment_is_continuous(-100.0, 0.0, 100.0, 5.0));
}
