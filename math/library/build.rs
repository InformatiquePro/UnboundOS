use std::{env, fs, path::PathBuf};

fn main() {
    let source = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("../../vendor/eigenmath/eigenmath.c");
    let text = fs::read_to_string(&source).unwrap();
    let body = text
        .split_once("const int primetab[NPRIME] = {")
        .and_then(|(_, rest)| rest.split_once("};"))
        .map(|(values, _)| values)
        .unwrap();
    let values: Vec<_> = body
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|value| !value.is_empty())
        .collect();
    assert_eq!(values.len(), 4_792);
    let output = format!(
        "#[unsafe(no_mangle)]\n#[unsafe(link_section = \".librecalc_prime_table\")]\npub static primetab: [i32; 4792] = [{}];\n",
        values.join(",")
    );
    let output_path = PathBuf::from(env::var("OUT_DIR").unwrap()).join("primetab.rs");
    fs::write(output_path, output).unwrap();
    println!("cargo:rerun-if-changed={}", source.display());
}
