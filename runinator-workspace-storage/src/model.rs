use crate::{
    Id,
    codec::{Binary, Decoder, Encoder},
    error::{Result, corrupt, invalid},
};
use std::collections::BTreeMap;
mod kind;
pub use self::kind::Kind;

/// Representation limits are format constants, not per-process heuristics.
pub const INLINE_LIMIT: usize = 128;
pub const TINY_LIMIT: usize = 64 * 1024;
pub const ZERO_RUN_MIN: usize = 4096;
pub(crate) const MAX_SYMLINK_TARGET_BYTES: usize = 4096;
pub(crate) const MAX_PAGE_EXTENTS: usize = 131_072;

mod page_extent;
pub use self::page_extent::PageExtent;

mod inode_data;
pub use self::inode_data::InodeData;

mod layout;
pub use layout::Layout;

mod chunk_ref;
pub use chunk_ref::ChunkRef;

mod page;
pub use page::Page;

mod radix_node;
pub use radix_node::RadixNode;

mod file_object;
pub use file_object::FileObject;

mod metadata;
pub use metadata::Metadata;

mod inode;
pub use inode::Inode;

mod link;
pub use link::Link;

mod workspace;
pub use workspace::Workspace;

mod revision;
pub use revision::Revision;
