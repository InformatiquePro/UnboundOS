// SPDX-License-Identifier: GPL-3.0-only

pub(crate) fn nice_step(raw: f64) -> f64 {
    if !raw.is_finite() || raw <= 0.0 {
        return 1.0;
    }
    let mut base = 1.0;
    while base * 10.0 <= raw {
        base *= 10.0;
    }
    while base > raw {
        base /= 10.0;
    }
    for multiple in [1.0, 2.0, 5.0, 10.0] {
        if base * multiple >= raw {
            return base * multiple;
        }
    }
    base * 10.0
}

pub(crate) fn floor_i32(value: f64) -> i32 {
    let integer = value as i32;
    if value < f64::from(integer) {
        integer.saturating_sub(1)
    } else {
        integer
    }
}

pub(crate) fn ceil_i32(value: f64) -> i32 {
    floor_i32(-value).saturating_neg()
}

pub(crate) fn x_to_pixel(value: f64, min: f64, max: f64, width: i16) -> i16 {
    (((value - min) / (max - min)) * f64::from(width)) as i16
}

pub(crate) fn y_to_pixel(value: f64, min: f64, max: f64, height: i16) -> i16 {
    (((max - value) / (max - min)) * f64::from(height)) as i16
}
