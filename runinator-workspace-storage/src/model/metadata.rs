#[allow(unused_imports)]
use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Metadata {
    pub mode: u32,
    pub created_ns: i64,
    pub modified_ns: i64,
    pub xattrs: BTreeMap<String, Vec<u8>>,
}

impl Default for Metadata {
    fn default() -> Self {
        Self {
            mode: 0o644,
            created_ns: 0,
            modified_ns: 0,
            xattrs: BTreeMap::new(),
        }
    }
}

const MAX_XATTRS: usize = 1024;
const MAX_XATTR_NAME_BYTES: usize = 255;
const MAX_XATTR_BYTES: usize = 65536;

impl Metadata {
    pub(super) fn write(&self, e: &mut Encoder) -> Result<()> {
        if self.xattrs.len() > MAX_XATTRS {
            return Err(invalid("invalid inode"));
        }
        e.u32(self.mode);
        e.i64(self.created_ns);
        e.i64(self.modified_ns);
        e.u32(self.xattrs.len() as u32);
        for (k, v) in &self.xattrs {
            if k.is_empty() || k.len() > MAX_XATTR_NAME_BYTES || v.len() > MAX_XATTR_BYTES {
                return Err(invalid("invalid xattr"));
            }
            e.string(k)?;
            e.bytes(v)?;
        }
        Ok(())
    }

    pub(super) fn read(d: &mut Decoder<'_>) -> Result<Self> {
        let mode = d.u32()?;
        let created_ns = d.i64()?;
        let modified_ns = d.i64()?;
        let n = d.u32()?;
        if n > MAX_XATTRS as u32 {
            return Err(corrupt("invalid inode"));
        }
        let mut xattrs = BTreeMap::new();
        let mut prev = String::new();
        for _ in 0..n {
            let k = d.string(MAX_XATTR_NAME_BYTES)?;
            if k <= prev {
                return Err(corrupt("unordered xattrs"));
            }
            prev = k.clone();
            xattrs.insert(k, d.bytes(MAX_XATTR_BYTES)?);
        }
        Ok(Self {
            mode,
            created_ns,
            modified_ns,
            xattrs,
        })
    }
}
