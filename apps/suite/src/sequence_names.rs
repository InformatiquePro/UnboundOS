// SPDX-License-Identifier: GPL-3.0-only

use alloc::{format, string::String};

use crate::{constants::NAMES, model::SequenceKind};

pub(crate) fn name(index: usize) -> &'static str {
    NAMES.get(index).copied().unwrap_or("?")
}

pub(crate) fn initial_label(index: usize, field: usize) -> String {
    let suffix = match field {
        0 => "₀",
        1 => "₁",
        _ => "",
    };
    format!("{}{suffix}", name(index))
}

pub(crate) fn default_expression(index: usize, kind: SequenceKind) -> String {
    let name = name(index);
    match kind {
        SequenceKind::Explicit => String::new(),
        SequenceKind::Recursive1 => format!("{name}n"),
        SequenceKind::Recursive2 => format!("{name}n+{name}nm1"),
    }
}

pub(crate) fn normalize_expression(index: usize, text: &str) -> String {
    let name = name(index);
    let previous = format!("{name}nm1");
    let current = format!("{name}n");
    text.replace(&previous, "u_nm1").replace(&current, "u_n")
}

pub(crate) fn rename_expression(text: &str, old_index: usize, new_index: usize) -> String {
    let old_name = name(old_index);
    let new_name = name(new_index);
    let old_previous = format!("{old_name}nm1");
    let new_previous = format!("{new_name}nm1");
    let old_current = format!("{old_name}n");
    let new_current = format!("{new_name}n");
    text.replace(&old_previous, &new_previous)
        .replace(&old_current, &new_current)
}
