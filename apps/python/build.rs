// SPDX-License-Identifier: GPL-3.0-only
use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let vendor = Path::new(&manifest_dir).join("../../vendor/micropython");
    let embed = vendor.join("micropython_embed");
    let ulab = Path::new(&manifest_dir).join("../../vendor/ulab/code");
    println!("cargo:rerun-if-changed={}", vendor.display());
    println!("cargo:rerun-if-changed={}", ulab.display());
    // The vendored port contains the calculator's ARM context-switch assembly. Rust unit tests
    // and host-side cargo checks only need the Rust surface, not a native MicroPython binary.
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("arm") {
        return;
    }

    fn c_files(folder: &Path) -> Vec<std::path::PathBuf> {
        let mut files: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|extension| extension == "c"))
            .collect();
        files.sort();
        files
    }
    fn c_files_within(folder: &Path) -> Vec<std::path::PathBuf> {
        let mut files = c_files(folder);
        let mut folders: Vec<_> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_dir())
            .collect();
        folders.sort();
        for folder in folders {
            files.extend(c_files_within(&folder));
        }
        files
    }
    let mut sources = c_files(&embed.join("py"));
    sources.extend(c_files(&embed.join("extmod")));
    sources.push(embed.join("shared/runtime/gchelper_generic.c"));
    sources.extend(c_files(&vendor.join("port")));
    sources.extend(c_files_within(&ulab));

    let mut build = cc::Build::new();
    build
        .files(sources)
        .include(vendor.join("port"))
        .include(&embed)
        .include(&ulab)
        .define("ULAB_CONFIG_FILE", "\"lc_ulab_config.h\"")
        .define("NDEBUG", None)
        .flag("-std=gnu99");
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("arm") {
        build
            .flag("-mcpu=cortex-m7")
            .flag("-mfpu=fpv5-d16")
            .flag("-mfloat-abi=hard");
    }
    build
        .flag("-fno-common")
        .flag("-ffunction-sections")
        .flag("-fdata-sections")
        // The firmware has no C exception unwinder.  Do not emit unwind tables for every
        // MicroPython/ulab function; they are dead weight in the final flash image.
        .flag("-fno-unwind-tables")
        .flag("-fno-asynchronous-unwind-tables")
        .opt_level_str("s")
        .warnings(false)
        .compile("micropython");
}
