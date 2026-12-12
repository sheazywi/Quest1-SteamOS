use std::{env, fs, path::PathBuf};
fn main() {
    let path = "../../device/q1-steamui-patch.py";
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap();
    for key in ["PATCH", "HAS_PATCH"] {
        let js = source
            .split_once(&format!("\n{key} = r'''"))
            .unwrap()
            .1
            .split_once("'''")
            .unwrap()
            .0;
        fs::write(PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(key), js).unwrap();
    }
}
