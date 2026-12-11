// SPDX-License-Identifier: GPL-3.0-only
// The text is in languages/*.json: see tools/i18n.rs.
include!(concat!(env!("OUT_DIR"), "/strings.rs"));

// Each language must label every toolbox item: checked when building.
const _: () = {
    let mut language = 0;
    while language < TABLE.len() {
        let mut category = 0;
        while category < crate::toolbox::SNIPPETS.len() {
            let labels = TABLE[language].toolbox_items[category].len();
            assert!(labels == crate::toolbox::SNIPPETS[category].len());
            category += 1;
        }
        language += 1;
    }
};
