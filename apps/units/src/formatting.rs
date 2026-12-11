use alloc::{format, string::String, vec};

const DISPLAY_ZERO_EPSILON: f64 = 5e-10;

pub fn format_number(value: f64) -> String {
    if value.is_nan() {
        return String::from("NaN");
    }
    if value.is_infinite() {
        return String::from(if value.is_sign_positive() {
            "inf"
        } else {
            "-inf"
        });
    }
    if value.abs() < DISPLAY_ZERO_EPSILON {
        return String::from("0");
    }

    let sign = if value < 0.0 { "-" } else { "" };
    let magnitude = value.abs();
    if !(1e-4..1e7).contains(&magnitude) {
        return format_scientific(sign, magnitude);
    }

    let scaled = (magnitude * 1_000_000.0 + 0.5) as u64;
    let integer = scaled / 1_000_000;
    let fraction = trim_zeros(scaled % 1_000_000, 6);
    if fraction.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{fraction}")
    }
}

fn format_scientific(sign: &str, mut magnitude: f64) -> String {
    let mut exponent = 0i32;
    while magnitude >= 10.0 {
        magnitude /= 10.0;
        exponent += 1;
    }
    while magnitude < 1.0 {
        magnitude *= 10.0;
        exponent -= 1;
    }
    let scaled = (magnitude * 10_000.0 + 0.5) as u64;
    let integer = scaled / 10_000;
    let fraction = trim_zeros(scaled % 10_000, 4);
    if fraction.is_empty() {
        format!("{sign}{integer}e{exponent}")
    } else {
        format!("{sign}{integer}.{fraction}e{exponent}")
    }
}

fn trim_zeros(mut value: u64, width: usize) -> String {
    if value == 0 {
        return String::new();
    }
    let mut buffer = vec![b'0'; width];
    for index in (0..width).rev() {
        buffer[index] = b'0' + (value % 10) as u8;
        value /= 10;
    }
    while buffer.last() == Some(&b'0') {
        buffer.pop();
    }
    String::from_utf8(buffer).unwrap_or_default()
}

pub fn integer_power(mut base: f64, exponent: i8) -> f64 {
    if exponent == 0 {
        return 1.0;
    }
    let mut result = 1.0;
    let mut remaining = exponent.unsigned_abs();
    while remaining > 0 {
        if remaining & 1 == 1 {
            result *= base;
        }
        base *= base;
        remaining >>= 1;
    }
    if exponent < 0 { 1.0 / result } else { result }
}
