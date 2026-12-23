// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};

use crate::constants::TABLE_MAX_ROWS;

pub(crate) fn abs(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

/// Parses settings with either decimal separator and optional scientific notation.
pub(crate) fn parse_number(text: &str) -> Option<f64> {
    let bytes = text.trim().as_bytes();
    if bytes.is_empty() {
        return None;
    }
    let mut index = 0;
    let mut sign = 1.0;
    if matches!(bytes[index], b'-' | b'+') {
        if bytes[index] == b'-' {
            sign = -1.0;
        }
        index += 1;
    }
    let mut mantissa = 0.0;
    let mut divisor = 1.0;
    let mut separator = false;
    let mut digits = 0usize;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_digit() {
            mantissa = mantissa * 10.0 + f64::from(byte - b'0');
            if separator {
                divisor *= 10.0;
            }
            digits += 1;
            index += 1;
        } else if matches!(byte, b'.' | b',') && !separator {
            separator = true;
            index += 1;
        } else {
            break;
        }
    }
    if digits == 0 {
        return None;
    }
    let mut exponent = 0i32;
    if index < bytes.len() && matches!(bytes[index], b'e' | b'E') {
        index += 1;
        let mut exponent_sign = 1i32;
        if index < bytes.len() && matches!(bytes[index], b'-' | b'+') {
            if bytes[index] == b'-' {
                exponent_sign = -1;
            }
            index += 1;
        }
        let mut exponent_digits = 0usize;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(i32::from(bytes[index] - b'0'));
            exponent_digits += 1;
            index += 1;
        }
        if exponent_digits == 0 {
            return None;
        }
        exponent = exponent.saturating_mul(exponent_sign);
    }
    if index != bytes.len() || !(-308..=308).contains(&exponent) {
        return None;
    }
    let mut power = 1.0;
    for _ in 0..exponent.unsigned_abs() {
        power *= 10.0;
    }
    let value = if exponent < 0 {
        sign * mantissa / divisor / power
    } else {
        sign * mantissa / divisor * power
    };
    value.is_finite().then_some(value)
}

pub(crate) fn normalize_values(values: &mut [f64; 3]) {
    if !values[0].is_finite() {
        values[0] = -5.0;
    }
    if !values[1].is_finite() {
        values[1] = 5.0;
    }
    if !values[2].is_finite() || values[2] <= 0.0 {
        values[2] = 1.0;
    }
    if values[1] < values[0] {
        values.swap(0, 1);
    }
    if values[1] <= values[0] {
        let candidate = values[0] + 1.0;
        if candidate.is_finite() && candidate > values[0] {
            values[1] = candidate;
        } else {
            let next = next_up(values[0]);
            if next.is_finite() {
                values[1] = next;
            } else {
                values[0] = next_down(values[1]);
            }
        }
    }
}

pub(crate) fn normalize_domain(domain: &mut Option<(f64, f64)>) {
    let Some((mut min, mut max)) = *domain else {
        return;
    };
    if !min.is_finite() || !max.is_finite() {
        *domain = None;
        return;
    }
    if min > max {
        core::mem::swap(&mut min, &mut max);
    }
    if min == max {
        let candidate = min + 1.0;
        if candidate.is_finite() && candidate > min {
            max = candidate;
        } else {
            let next = next_up(min);
            if next.is_finite() {
                max = next;
            } else {
                min = next_down(max);
            }
        }
    }
    *domain = Some((min, max));
}

fn next_up(value: f64) -> f64 {
    if value == 0.0 {
        return f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits + 1 } else { bits - 1 })
}

fn next_down(value: f64) -> f64 {
    if value == 0.0 {
        return -f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits - 1 } else { bits + 1 })
}

/// Counts inclusive table rows without truncation errors or integer overflow.
pub(crate) fn table_row_count(start: f64, end: f64, step: f64) -> usize {
    let span = end - start;
    if !span.is_finite() || !step.is_finite() || span <= 0.0 || step <= 0.0 {
        return 1;
    }
    let ratio = span / step;
    if !ratio.is_finite() || ratio >= (TABLE_MAX_ROWS - 1) as f64 {
        return TABLE_MAX_ROWS;
    }
    let whole = ratio as usize;
    let fraction = ratio - whole as f64;
    let tolerance = 1e-10 * (1.0 + abs(ratio));
    let intervals = whole + usize::from(1.0 - fraction <= tolerance);
    (intervals + 1).clamp(1, TABLE_MAX_ROWS)
}

fn trim_fixed(mut text: String) -> String {
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    if text == "-0" || text.is_empty() {
        String::from("0")
    } else {
        text
    }
}

fn scientific(value: f64) -> String {
    let text = format!("{value:.5e}");
    let Some(split) = text.find('e') else {
        return text;
    };
    let mantissa = trim_fixed(String::from(&text[..split]));
    let exponent_text = &text[split + 1..];
    let (sign, digits) = match exponent_text.as_bytes().first() {
        Some(b'+') => ("", &exponent_text[1..]),
        Some(b'-') => ("-", &exponent_text[1..]),
        _ => ("", exponent_text),
    };
    let digits = digits.trim_start_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    format!("{mantissa}e{sign}{digits}")
}

pub(crate) fn format_number(value: f64) -> String {
    if !value.is_finite() {
        return String::from("-");
    }
    let magnitude = abs(value);
    if magnitude >= 1e9 || (magnitude > 0.0 && magnitude < 1e-4) {
        return scientific(value);
    }
    let decimals = if magnitude >= 1e6 {
        1
    } else if magnitude >= 1e3 {
        3
    } else if magnitude >= 1.0 {
        6
    } else {
        8
    };
    trim_fixed(format!("{value:.decimals$}"))
}
