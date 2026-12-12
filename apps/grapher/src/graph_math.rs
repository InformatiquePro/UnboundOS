// SPDX-License-Identifier: GPL-3.0-only

use crate::numbers::abs;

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

pub(crate) fn x_to_pixel(value: f64, min: f64, max: f64, width: i16) -> i16 {
    (((value - min) / (max - min)) * f64::from(width)) as i16
}

pub(crate) fn y_to_pixel(value: f64, min: f64, max: f64, height: i16) -> i16 {
    (((max - value) / (max - min)) * f64::from(height)) as i16
}

pub(crate) fn segment_is_continuous(
    previous: f64,
    middle: f64,
    current: f64,
    visible_height: f64,
) -> bool {
    previous.is_finite()
        && middle.is_finite()
        && current.is_finite()
        && visible_height.is_finite()
        && visible_height > 0.0
        && abs(current - previous) <= visible_height * 2.0
        && abs(middle - (previous + current) / 2.0) <= visible_height * 2.0
}
