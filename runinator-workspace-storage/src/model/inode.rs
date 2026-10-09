#[allow(unused_imports)]
use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Inode {
    pub links: u64,
    pub metadata: Metadata,
    pub data: InodeData,
}

impl Binary for Inode {
    fn encode(&self) -> Result<Vec<u8>> {
        if self.links == 0 {
            return Err(invalid("invalid inode"));
        }
        let mut e = Encoder::new();
        e.u64(self.links);
        self.metadata.write(&mut e)?;
        match &self.data {
            InodeData::File(id) => {
                e.u8(1);
                e.id(*id);
            }
            InodeData::Directory(root) => {
                e.u8(2);
                e.optional_id(*root);
            }
            InodeData::Symlink(s) => {
                if !InodeData::valid_symlink_target(s) {
                    return Err(invalid("invalid symlink target"));
                }
                e.u8(3);
                e.string(s)?;
            }
        }
        e.finish()
    }
    fn decode(b: &[u8]) -> Result<Self> {
        let mut d = Decoder::new(b)?;
        let links = d.u64()?;
        if links == 0 {
            return Err(corrupt("invalid inode"));
        }
        let metadata = Metadata::read(&mut d)?;
        let data = match d.u8()? {
            1 => InodeData::File(d.id()?),
            2 => InodeData::Directory(d.optional_id()?),
            3 => {
                let target = d.string(MAX_SYMLINK_TARGET_BYTES)?;
                if !InodeData::valid_symlink_target(&target) {
                    return Err(corrupt("invalid symlink target"));
                }
                InodeData::Symlink(target)
            }
            _ => return Err(corrupt("invalid inode type")),
        };
        d.finish()?;
        Ok(Self {
            links,
            metadata,
            data,
        })
    }
}
