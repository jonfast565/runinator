use super::*;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PageExtent {
    Data(ChunkRef),
    Zero(u32),
}

impl PageExtent {
    pub fn len(&self) -> u32 {
        match self {
            Self::Data(c) => c.len,
            Self::Zero(n) => *n,
        }
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
