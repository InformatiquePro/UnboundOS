// SPDX-License-Identifier: GPL-3.0-only

pub(crate) fn recursive_1<F>(initial: f64, n: i32, mut evaluate: F) -> f64
where
    F: FnMut(f64, i32) -> f64,
{
    if n < 0 {
        return f64::NAN;
    }
    let mut current = initial;
    for target in 1..=n {
        current = evaluate(current, target - 1);
    }
    current
}

pub(crate) fn recursive_2<F>(initial: [f64; 2], n: i32, mut evaluate: F) -> f64
where
    F: FnMut(f64, f64, i32) -> f64,
{
    if n < 0 {
        return f64::NAN;
    }
    if n == 0 {
        return initial[0];
    }
    let (mut previous, mut current) = (initial[0], initial[1]);
    for target in 2..=n {
        let next = evaluate(current, previous, target - 1);
        previous = current;
        current = next;
    }
    current
}
