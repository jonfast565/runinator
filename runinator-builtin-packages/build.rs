use runinator_pack::packages::{PackageSource, archive_contents};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

fn main() {
    let root = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
        .parent()
        .unwrap()
        .to_path_buf();
    let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let sources = rust_sources(&root, &output);
    let directory = root.join("packages/builtin");
    println!("cargo:rerun-if-changed={}", directory.display());
    println!(
        "cargo:rerun-if-changed={}",
        root.join("sdk/python").display()
    );
    let mut packages: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.join("runinator-package.json").is_file())
        .collect();
    packages.sort();
    let mut generated = String::from("pub const PACKAGES: &[BuiltinPackage] = &[\n");
    for package in packages {
        let name = package.file_name().unwrap().to_str().unwrap();
        let staged = output.join("staged").join(name);
        if staged.exists() {
            fs::remove_dir_all(&staged).unwrap();
        }
        copy_tree(&package, &staged);
        let manifest = runinator_pack::packages::PackageManifest::load(&staged).unwrap();
        if manifest.runtime.runtime.starts_with("rust") {
            copy_tree(&sources, &staged.join("source"));
        }
        let source = PackageSource::load(&staged).unwrap();
        let archive = output.join(format!("{name}.zip"));
        fs::write(&archive, &source.archive.bytes).unwrap();
        let manifest_path = package.join("runinator-package.json");
        generated.push_str(&format!("BuiltinPackage {{ manifest: include_str!({:?}), archive: include_bytes!({:?}), digest: {:?} }},\n", manifest_path, archive, source.archive.digest));
    }
    generated.push_str("];\n");
    fs::write(output.join("packages.rs"), generated).unwrap();
}

fn rust_sources(root: &Path, output: &Path) -> PathBuf {
    let mut members = BTreeSet::new();
    collect_dependencies(root, "runinator-builtin-package", &mut members);
    let sources = output.join("rust-source");
    if sources.exists() {
        fs::remove_dir_all(&sources).unwrap();
    }
    fs::create_dir_all(&sources).unwrap();
    let mut manifest: toml::Value =
        toml::from_str(&fs::read_to_string(root.join("Cargo.toml")).unwrap()).unwrap();
    manifest["workspace"]["members"] =
        toml::Value::Array(members.iter().cloned().map(toml::Value::String).collect());
    fs::write(
        sources.join("Cargo.toml"),
        toml::to_string(&manifest).unwrap(),
    )
    .unwrap();
    fs::copy(root.join("Cargo.lock"), sources.join("Cargo.lock")).unwrap();
    println!(
        "cargo:rerun-if-changed={}",
        root.join("Cargo.toml").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        root.join("Cargo.lock").display()
    );
    for member in members {
        copy_tree(&root.join(&member), &sources.join(&member));
    }
    // Metadata declarations refer to the canonical source manifests using include_str!.
    copy_tree(
        &root.join("packages/builtin"),
        &sources.join("packages/builtin"),
    );
    copy_tree(&root.join("sdk/python"), &sources.join("sdk/python"));
    // Normalize the smaller workspace while retaining every registry version from the release
    // lockfile. generate-lockfile would resolve newer versions from the local registry index.
    let status = std::process::Command::new(std::env::var_os("CARGO").unwrap())
        .args([
            "update",
            "--quiet",
            "--workspace",
            "--offline",
            "--manifest-path",
        ])
        .arg(sources.join("Cargo.toml"))
        .status()
        .expect("normalize bundled Rust lockfile");
    assert!(
        status.success(),
        "bundled Rust lockfile normalization failed"
    );
    sources
}

fn collect_dependencies(root: &Path, member: &str, members: &mut BTreeSet<String>) {
    if !members.insert(member.to_owned()) {
        return;
    }
    let directory = root.join(member);
    let manifest: toml::Value =
        toml::from_str(&fs::read_to_string(directory.join("Cargo.toml")).unwrap()).unwrap();
    collect_paths(root, &directory, &manifest, members);
}

fn collect_paths(
    root: &Path,
    directory: &Path,
    value: &toml::Value,
    members: &mut BTreeSet<String>,
) {
    match value {
        toml::Value::Table(table) => {
            if let Some(path) = table.get("path").and_then(toml::Value::as_str) {
                let dependency = directory.join(path);
                if dependency.join("Cargo.toml").is_file() {
                    // Compare canonical forms: Windows canonicalizes to a verbatim `\\?\` path.
                    let dependency = dependency.canonicalize().unwrap();
                    let workspace = root.canonicalize().unwrap();
                    let member = dependency
                        .strip_prefix(&workspace)
                        .expect("builtin dependencies must be in the workspace")
                        .components()
                        .map(|component| component.as_os_str().to_str().unwrap())
                        .collect::<Vec<_>>()
                        .join("/");
                    collect_dependencies(root, &member, members);
                }
            }
            for value in table.values() {
                collect_paths(root, directory, value, members);
            }
        }
        toml::Value::Array(values) => {
            for value in values {
                collect_paths(root, directory, value, members);
            }
        }
        _ => {}
    }
}

fn copy_tree(source: &Path, destination: &Path) {
    println!("cargo:rerun-if-changed={}", source.display());
    for file in archive_contents(source, &[]).unwrap() {
        let target = destination.join(&file);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(source.join(&file), target).unwrap();
    }
}
