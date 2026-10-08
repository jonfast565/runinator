use super::*;
use std::io::Write;

fn archive(profile_id: uuid::Uuid, file: &[u8], declared: &[u8]) -> Vec<u8> {
    let manifest = serde_json::json!({
        "version": 1,
        "profile_id": profile_id,
        "config_digest": "config",
        "files": [{
            "path": ".tool/session.json",
            "sha256": sha256_hex(declared),
            "size": declared.len(),
        }],
    });
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options =
        zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    writer
        .start_file(".runinator-profile.json", options)
        .unwrap();
    writer
        .write_all(&serde_json::to_vec(&manifest).unwrap())
        .unwrap();
    writer.start_file(".tool/session.json", options).unwrap();
    writer.write_all(file).unwrap();
    writer.finish().unwrap().into_inner()
}

#[test]
fn manifest_is_verified_and_removed_after_unpacking() {
    let id = uuid::Uuid::new_v4();
    let root = std::env::temp_dir().join(format!("runinator-unpack-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    unpack(&archive(id, b"token", b"token"), &root, id, "config").unwrap();
    assert_eq!(fs::read(root.join(".tool/session.json")).unwrap(), b"token");
    assert!(!root.join(".runinator-profile.json").exists());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn manifest_tampering_is_rejected() {
    let id = uuid::Uuid::new_v4();
    let root = std::env::temp_dir().join(format!("runinator-unpack-test-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    assert!(unpack(&archive(id, b"tampered", b"token"), &root, id, "config").is_err());
    fs::remove_dir_all(root).unwrap();
}
