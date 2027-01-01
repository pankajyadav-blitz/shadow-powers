use std::{env, fs, path::Path};

fn list_files(folder: &Path, files: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).expect("assets folder is readable") {
        let path = entry.expect("asset entry is readable").path();
        if path.is_dir() {
            list_files(&path, files);
        } else {
            files.push(path);
        }
    }
}

fn main() {
    let assets = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    let mut files = Vec::new();
    list_files(&assets, &mut files);
    files.sort();
    let entries: String = files
        .iter()
        .map(|file| {
            let name = file.strip_prefix(&assets).unwrap().to_str().unwrap().replace('\\', "/");
            format!("({name:?}, include_bytes!({:?})),\n", file.to_str().unwrap())
        })
        .collect();
    let target = Path::new(&env::var("OUT_DIR").unwrap()).join("bundled_files.rs");
    fs::write(target, format!("pub static BUNDLED_FILES: &[(&str, &[u8])] = &[\n{entries}];\n")).unwrap();
    println!("cargo::rerun-if-changed=assets");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let resources = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("icon/windows.res");
        println!("cargo::rerun-if-changed=icon/windows.res");
        println!("cargo::rustc-link-arg-bins={}", resources.display());
    }
}
