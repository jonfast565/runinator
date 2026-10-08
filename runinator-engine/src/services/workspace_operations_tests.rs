use super::*;

#[test]
fn scope_names_become_safe_local_key_segments() {
    assert_eq!(safe_segment("phase / shard"), "phase---shard");
    assert_eq!(safe_segment("processing"), "processing");
}
