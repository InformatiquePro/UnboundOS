// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};

pub(crate) fn abs(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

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

pub(crate) fn parse_integer(text: &str) -> Option<i32> {
    text.trim().parse().ok()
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
    let exponent = &text[split + 1..];
    let (sign, digits) = match exponent.as_bytes().first() {
        Some(b'+') => ("", &exponent[1..]),
        Some(b'-') => ("-", &exponent[1..]),
        _ => ("", exponent),
    };
    let digits = digits.trim_start_matches('0');
    format!(
        "{mantissa}e{sign}{}",
        if digits.is_empty() { "0" } else { digits }
    )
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
