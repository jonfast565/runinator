use runinator_workspace_storage::{
    codec::{Binary, Encoder},
    model::{Inode, InodeData, Metadata},
};
fn encoded(attrs: &[(&str, &[u8])]) -> Vec<u8> {
    let mut e = Encoder::new();
    e.u64(2);
    e.u32(0o755);
    e.i64(-1);
    e.i64(42);
    e.u32(attrs.len() as u32);
    for (key, value) in attrs {
        e.string(key).unwrap();
        e.bytes(value).unwrap();
    }
    e.u8(2);
    e.optional_id(None);
    e.finish().unwrap()
}
#[test]
fn metadata_owner_preserves_inode_bytes_and_sorted_xattrs() {
    let attrs = [("user.first", &b"one"[..]), ("user.second", &b"two"[..])];
    let inode = Inode {
        links: 2,
        metadata: Metadata {
            mode: 0o755,
            created_ns: -1,
            modified_ns: 42,
            xattrs: attrs
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_vec()))
                .collect(),
        },
        data: InodeData::Directory(None),
    };
    assert_eq!(inode.encode().unwrap(), encoded(&attrs));
    assert_eq!(Inode::decode(&encoded(&attrs)).unwrap(), inode);
}
#[test]
fn metadata_decode_rejects_duplicate_unordered_and_empty_keys() {
    for attrs in [
        vec![("b", &b"x"[..]), ("a", &b"y"[..])],
        vec![("a", &b"x"[..]), ("a", &b"y"[..])],
        vec![("", &b"x"[..])],
    ] {
        assert!(Inode::decode(&encoded(&attrs)).is_err());
    }
}
#[test]
fn metadata_value_limits_apply_to_encode_and_decode() {
    let too_large = vec![0; 65537];
    let inode = Inode {
        links: 2,
        metadata: Metadata {
            mode: 0o755,
            created_ns: -1,
            modified_ns: 42,
            xattrs: [("user.large".to_string(), too_large.clone())].into(),
        },
        data: InodeData::Directory(None),
    };
    assert!(inode.encode().is_err());
    assert!(Inode::decode(&encoded(&[("user.large", &too_large)])).is_err());
}
