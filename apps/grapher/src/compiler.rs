// SPDX-License-Identifier: GPL-3.0-only

use alloc::string::String;
use librecalc_math::CompiledFn;

use crate::{
    classification::classify,
    model::{FunctionKind, State},
};

pub(crate) fn recompile(state: &mut State) {
    let State {
        functions,
        dirty,
        ctx,
        ..
    } = state;
    *dirty = false;
    librecalc_math::reset_arena(ctx);
    for function in functions.iter_mut() {
        function.compiled = None;
        function.valid = false;
        function.kind = FunctionKind::Other;
        let text = String::from(function.text.trim());
        if text.is_empty() {
            continue;
        }
        if let Ok(id) = librecalc_math::parse(ctx, &text) {
            let mut compiled = CompiledFn::default();
            if librecalc_math::compile(ctx, id, &mut compiled).is_ok() {
                function.kind = classify(ctx, &compiled, &text);
                function.compiled = Some(compiled);
                function.valid = true;
            }
        }
    }
}
