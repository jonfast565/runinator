use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// A semantic version (major.minor.patch) for workflow definitions. It serializes and deserializes
/// as a dotted string; the source parser separately accepts its `v1` shorthand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

mod sem_ver_bump;
pub use self::sem_ver_bump::SemVerBump;

impl SemVer {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// bump and reset lower components, mirroring conventional semver increments.
    pub const fn bump(self, level: SemVerBump) -> Self {
        match level {
            SemVerBump::Major => Self::new(self.major + 1, 0, 0),
            SemVerBump::Minor => Self::new(self.major, self.minor + 1, 0),
            SemVerBump::Patch => Self::new(self.major, self.minor, self.patch + 1),
        }
    }
}

impl Default for SemVer {
    fn default() -> Self {
        Self::new(1, 0, 0)
    }
}

impl fmt::Display for SemVer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

impl FromStr for SemVer {
    type Err = String;

    /// Parse `major.minor.patch`; source-level shorthand may omit trailing components.
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let value = value.trim();
        if value.is_empty() {
            return Err("empty semver".into());
        }
        let mut parts = value.split('.');
        let parse_part = |part: Option<&str>| -> Result<u64, String> {
            match part {
                Some(part) => part
                    .trim()
                    .parse::<u64>()
                    .map_err(|err| format!("invalid semver component '{part}': {err}")),
                None => Ok(0),
            }
        };
        let major = parse_part(parts.next())?;
        let minor = parse_part(parts.next())?;
        let patch = parse_part(parts.next())?;
        if parts.next().is_some() {
            return Err(format!("semver '{value}' has too many components"));
        }
        Ok(Self::new(major, minor, patch))
    }
}

impl Serialize for SemVer {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for SemVer {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        String::deserialize(deserializer)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests;
