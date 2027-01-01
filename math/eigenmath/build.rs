// SPDX-License-Identifier: GPL-3.0-only
use std::path::Path;

fn main() {
    let vendor = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/eigenmath");
    for file in ["eigenmath.c", "port.c", "port.h"] {
        println!("cargo:rerun-if-changed={}", vendor.join(file).display());
    }
    let target = std::env::var("TARGET").unwrap_or_default();
    let mut build = cc::Build::new();
    build
        .files([vendor.join("eigenmath.c"), vendor.join("port.c")])
        .include(&vendor)
        .flag("-ffunction-sections")
        .flag("-fdata-sections")
        .opt_level_str("s")
        .warnings(false);
    if target.starts_with("thumb") {
        // The M7 has a double-precision FPU, and Eigenmath computes in doubles.
        build
            .flag("-mcpu=cortex-m7")
            .flag("-mfpu=fpv5-d16")
            .flag("-mfloat-abi=hard")
            .flag("-ffreestanding")
            .define("LIBRECALC_SHARED_PRIMETAB", None);
    } else {
        build.define("LIBRECALC_EIGENMATH_HOST", None);
        println!("cargo:rustc-link-lib=m");
    }
    build.compile("eigenmath");
}
