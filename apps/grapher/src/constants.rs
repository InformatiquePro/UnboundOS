// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::color::{EMERALD_600, ROSE_500, SKY_400, VIOLET_500};

pub(crate) const MAX_FUNCS: usize = 4;
pub(crate) const MAX_EXPR: usize = 64;
pub(crate) const PLOT_W: i16 = 300;
pub(crate) const PLOT_H: i16 = 150;
pub(crate) const TABLE_VISIBLE: usize = 8;
pub(crate) const TABLE_MAX_ROWS: usize = 1000;
pub(crate) const TEMPLATE_WINDOW: usize = 6;

pub(crate) const COLORS: [u16; MAX_FUNCS] = [SKY_400, EMERALD_600, ROSE_500, VIOLET_500];
pub(crate) const NAMES: [&str; MAX_FUNCS] = ["f", "g", "h", "k"];
pub(crate) const TEMPLATES: [&str; 11] = [
    "x", "x^2", "x^3", "1/x", "sqrt(x)", "sin(x)", "cos(x)", "exp(x)", "ln(x)", "abs(x)", "",
];
