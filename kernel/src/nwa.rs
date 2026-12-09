// SPDX-License-Identifier: GPL-3.0-only
//! Compatibility facade for the split NWA driver.

#[path = "nwa_driver/mod.rs"]
mod driver;

pub(crate) use driver::{
    delete, draw_string, entry, finalize, heap_end, launch, list, prepare, reserve, runtime_base,
    runtime_capacity,
};
