// SPDX-License-Identifier: GPL-3.0-only
include!("../../tools/i18n.rs");

fn main() {
    generate_strings("redox");
    generate_strings_as("chemistry", "chemistry.rs");
}
