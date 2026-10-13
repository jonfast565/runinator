use std::{fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .join("sdk/python/runinator_sdk");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files: Vec<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "py"))
        .collect();
    files.sort();
    let mut generated = String::from("pub const PYTHON_FILES: &[(&str, &[u8])] = &[\n");
    for file in files {
        let name = format!(
            "runinator_sdk/{}",
            file.file_name().unwrap().to_str().unwrap()
        );
        generated.push_str(&format!("({name:?}, include_bytes!({file:?})),\n"));
    }
    generated.push_str("];\n");
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("python_sdk.rs"),
        generated,
    )
    .unwrap();
}
