use std::{fs, path::PathBuf};

fn main() {
    let sdk_root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .join("sdk");
    let root = sdk_root.join("python/runinator_sdk");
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
    println!("cargo:rerun-if-changed={}", sdk_root.display());
    let mut bundles = String::from("pub const BUNDLES: &[(&str, &[(&str, &[u8])])] = &[\n");
    let mut directories: Vec<_> = fs::read_dir(&sdk_root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir() && path.join("bundle.json").is_file())
        .collect();
    directories.sort();
    for directory in directories {
        let family = directory.file_name().unwrap().to_str().unwrap();
        let mut sources = Vec::new();
        collect(&directory, &mut sources);
        sources.sort();
        bundles.push_str(&format!("({family:?}, &[\n"));
        for source in sources {
            let relative = source
                .strip_prefix(&directory)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            let name = format!(".runinator-sdk/{family}/{relative}");
            bundles.push_str(&format!("({name:?}, include_bytes!({source:?})),\n"));
        }
        let shared_family = match family {
            "csharp" | "fsharp" | "vbnet" => Some("dotnet"),
            "c" | "cpp" | "fortran" | "ada" | "cobol" | "haskell" | "ocaml" | "commonlisp" => {
                Some("native")
            }
            _ => None,
        };
        if let Some(shared_family) = shared_family {
            let shared = sdk_root.join(shared_family);
            let mut files = Vec::new();
            collect(&shared, &mut files);
            files.sort();
            for source in files {
                let relative = source
                    .strip_prefix(&shared)
                    .unwrap()
                    .to_str()
                    .unwrap()
                    .replace('\\', "/");
                let name = format!(".runinator-sdk/{shared_family}/{relative}");
                bundles.push_str(&format!("({name:?}, include_bytes!({source:?})),\n"));
            }
        }
        bundles.push_str("]),\n");
    }
    bundles.push_str("];\n");
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("bundles.rs"),
        bundles,
    )
    .unwrap();
    let template_root = sdk_root.join("templates");
    let mut templates = String::from("pub const TEMPLATES: &[(&str, &[(&str, &[u8])])] = &[\n");
    let mut directories: Vec<_> = fs::read_dir(&template_root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .collect();
    directories.sort();
    for directory in directories {
        let language = directory.file_name().unwrap().to_str().unwrap();
        templates.push_str(&format!("({language:?}, &[\n"));
        let mut files = Vec::new();
        collect(&directory, &mut files);
        files.sort();
        for file in files {
            let name = file
                .strip_prefix(&directory)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            templates.push_str(&format!("({name:?}, include_bytes!({file:?})),\n"));
        }
        templates.push_str("]),\n");
    }
    templates.push_str("];\n");
    fs::write(
        PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("templates.rs"),
        templates,
    )
    .unwrap();
}

fn collect(directory: &std::path::Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if matches!(
            name,
            "tests" | "target" | "node_modules" | "__pycache__" | "bin" | "obj"
        ) {
            continue;
        }
        if path.is_dir() {
            collect(&path, files);
        } else {
            files.push(path);
        }
    }
}
