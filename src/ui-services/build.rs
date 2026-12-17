//! Build script: extracts the two JavaScript payloads (`PATCH` and `HAS_PATCH`) from
//! `device/q1-steamui-patch.py` and writes them into `OUT_DIR` for `include_str!`.

use std::{env, fs, path::PathBuf};

/// Extracts the body of a Python raw triple-quoted assignment named `key` from `source`.
fn extract_assignment<'a>(source: &'a str, key: &str) -> &'a str {
    let marker = format!("\n{key} = r'''");
    let after_marker = source
        .split_once(&marker)
        .unwrap_or_else(|| panic!("missing {key} assignment"))
        .1;
    after_marker
        .split_once("'''")
        .unwrap_or_else(|| panic!("unterminated {key} assignment"))
        .0
}

fn main() {
    let patch_script = "../../device/q1-steamui-patch.py";
    println!("cargo:rerun-if-changed={patch_script}");

    let source = fs::read_to_string(patch_script).unwrap();
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for key in ["PATCH", "HAS_PATCH"] {
        let snippet = extract_assignment(&source, key);
        fs::write(out_dir.join(key), snippet).unwrap();
    }
}
