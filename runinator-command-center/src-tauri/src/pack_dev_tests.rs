use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{resolve_pack_path, resolve_pack_path_from};

fn checkout() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("runinator-dev-pack-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn relative_pack_path_falls_back_to_the_checkout() {
    let checkout = checkout();
    fs::create_dir_all(checkout.join("packs/demo")).unwrap();

    let resolved = resolve_pack_path_from("packs/demo", &checkout);

    assert_eq!(
        resolved,
        checkout.join("packs/demo").canonicalize().unwrap()
    );
    fs::remove_dir_all(checkout).unwrap();
}

#[test]
fn missing_pack_path_is_left_as_typed() {
    let checkout = checkout();

    let resolved = resolve_pack_path_from("packs/missing", &checkout);

    assert_eq!(resolved, Path::new("packs/missing"));
    fs::remove_dir_all(checkout).unwrap();
}

#[test]
fn absolute_pack_path_is_kept() {
    let absolute = checkout().join("elsewhere");

    let resolved = resolve_pack_path_from(&absolute.display().to_string(), Path::new("/unused"));

    assert_eq!(resolved, absolute);
}

#[test]
fn repository_packs_resolve_from_this_build() {
    assert!(resolve_pack_path("packs/hello-world").is_dir());
}

#[test]
fn dev_view_default_pack_inspects_from_the_app_directory() {
    let result = super::inspect_pack("packs/hello-world".into(), None).unwrap();

    assert!(!result.workflows.is_empty());
    assert!(!result.files.is_empty());
}
