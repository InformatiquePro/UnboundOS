// SPDX-License-Identifier: GPL-3.0-only

use librecalc_math::CompiledFn;

use crate::{model::State, sequence_names::normalize_expression};

pub(crate) fn recompile(state: &mut State) {
    librecalc_math::reset_arena(&mut state.ctx);
    for (index, sequence) in state.sequences.iter_mut().enumerate() {
        sequence.compiled = None;
        sequence.valid = false;
        let text = normalize_expression(index, sequence.text.trim());
        if text.is_empty() {
            continue;
        }
        if let Ok(id) = librecalc_math::parse(&mut state.ctx, &text) {
            let mut compiled = CompiledFn::default();
            if librecalc_math::compile(&state.ctx, id, &mut compiled).is_ok() {
                sequence.compiled = Some(compiled);
                sequence.valid = true;
            }
        }
    }
    state.dirty = false;
}
