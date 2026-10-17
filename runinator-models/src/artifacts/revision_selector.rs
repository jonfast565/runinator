#[allow(unused_imports)]
use super::*;

/// An authored `@revision(...)` selector before apply resolves it to an immutable pin.
///
/// `Pinned(N)` names one revision; `Latest` pins whatever revision is newest when the pack is
/// applied. On the wire a pinned selector is a JSON integer and `latest` is the string `"latest"`,
/// so payloads written before `latest` existed still decode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RevisionSelector {
    Pinned(i64),
    Latest,
}

impl RevisionSelector {
    pub const LATEST: &'static str = "latest";

    /// The exact revision, when this selector names one.
    pub fn pinned(self) -> Option<i64> {
        match self {
            Self::Pinned(revision) => Some(revision),
            Self::Latest => None,
        }
    }

    pub fn is_latest(self) -> bool {
        self == Self::Latest
    }
}

impl fmt::Display for RevisionSelector {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Pinned(revision) => write!(f, "{revision}"),
            Self::Latest => f.write_str(Self::LATEST),
        }
    }
}

impl Serialize for RevisionSelector {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Pinned(revision) => serializer.serialize_i64(*revision),
            Self::Latest => serializer.serialize_str(Self::LATEST),
        }
    }
}

impl<'de> Deserialize<'de> for RevisionSelector {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct SelectorVisitor;

        impl serde::de::Visitor<'_> for SelectorVisitor {
            type Value = RevisionSelector;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a revision number or \"latest\"")
            }

            fn visit_i64<E: serde::de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(RevisionSelector::Pinned(value))
            }

            fn visit_u64<E: serde::de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(RevisionSelector::Pinned)
                    .map_err(|_| E::custom("revision number is out of range"))
            }

            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                if value == RevisionSelector::LATEST {
                    return Ok(RevisionSelector::Latest);
                }
                Err(E::invalid_value(serde::de::Unexpected::Str(value), &self))
            }
        }

        deserializer.deserialize_any(SelectorVisitor)
    }
}
