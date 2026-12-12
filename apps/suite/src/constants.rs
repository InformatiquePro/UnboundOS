// SPDX-License-Identifier: GPL-3.0-only

use graphite_ui::color::{EMERALD_600, ROSE_500, SKY_400, VIOLET_500};

pub(crate) const MAX_SEQUENCES: usize = 4;
pub(crate) const MAX_EXPR: usize = 64;
pub(crate) const TABLE_VISIBLE: usize = 7;
pub(crate) const TABLE_MAX_ROWS: i32 = 1000;
pub(crate) const MAX_RECURSIVE_INDEX: i32 = 10_000;
pub(crate) const PLOT_W: i16 = 300;
pub(crate) const PLOT_H: i16 = 150;
pub(crate) const COLORS: [u16; MAX_SEQUENCES] = [SKY_400, EMERALD_600, ROSE_500, VIOLET_500];
pub(crate) const NAMES: [&str; MAX_SEQUENCES] = ["U", "V", "W", "X"];
