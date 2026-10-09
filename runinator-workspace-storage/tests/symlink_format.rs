use runinator_workspace_storage::{
    codec::{Binary, Encoder},
    model::{Inode, InodeData, Metadata},
};
fn encoded(target: &str) -> Vec<u8> {
    let mut e = Encoder::new();
    e.u64(1);
    e.u32(0o644);
    e.i64(0);
    e.i64(0);
    e.u32(0);
    e.u8(3);
    e.string(target).unwrap();
    e.finish().unwrap()
}
#[test]
fn symlink_codec_preserves_canonical_bytes_and_virtual_root_targets() {
    for target in ["../sibling", "/virtual/root", "日本語", &"a".repeat(4096)] {
        let inode = Inode {
            links: 1,
            metadata: Metadata::default(),
            data: InodeData::Symlink(target.into()),
        };
        assert_eq!(inode.encode().unwrap(), encoded(target));
        assert_eq!(Inode::decode(&encoded(target)).unwrap(), inode);
    }
}
#[test]
fn encode_and_decode_reject_the_same_invalid_targets() {
    for target in [
        "",
        "nul\0target",
        "back\\slash",
        &"a".repeat(4097),
        &"é".repeat(2049),
    ] {
        let inode = Inode {
            links: 1,
            metadata: Metadata::default(),
            data: InodeData::Symlink(target.into()),
        };
        assert!(inode.encode().is_err());
        assert!(Inode::decode(&encoded(target)).is_err());
    }
}
