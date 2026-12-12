// SPDX-License-Identifier: GPL-3.0-only

/// Returns `(high positive power, negative power)` for explicit exponents.
pub(crate) fn exponent_flags(text: &str) -> (bool, bool) {
    let bytes = text.as_bytes();
    let mut index = 0;
    let mut high = false;
    let mut negative = false;
    while index < bytes.len() {
        if bytes[index] != b'^' {
            index += 1;
            continue;
        }
        index += 1;
        if index < bytes.len() && bytes[index] == b'(' {
            index += 1;
        }
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        let mut current_negative = false;
        if index < bytes.len() && bytes[index] == b'-' {
            negative = true;
            current_negative = true;
            index += 1;
        } else if index < bytes.len() && bytes[index] == b'+' {
            index += 1;
        }
        let mut value = 0u32;
        let mut digits = false;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            value = value
                .saturating_mul(10)
                .saturating_add(u32::from(bytes[index] - b'0'));
            digits = true;
            index += 1;
        }
        high |= !current_negative && digits && value >= 4;
    }
    (high, negative)
}
