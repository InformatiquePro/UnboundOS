// SPDX-License-Identifier: GPL-3.0-only
// The text is in languages/*.json: see tools/i18n.rs.
use crate::data::{Element, Family, State};

include!(concat!(env!("OUT_DIR"), "/strings.rs"));

impl Strings {
    pub fn name(&self, element: &Element) -> &'static str {
        crate::chemistry::get().element_names[usize::from(element.z) - 1]
    }

    pub fn family(&self, family: Family) -> &'static str {
        self.families[family as usize]
    }

    pub fn state(&self, state: State) -> &'static str {
        self.states[state as usize]
    }
}
