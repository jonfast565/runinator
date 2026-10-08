//! what the store knows about an object besides its bytes.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::range::ResolvedRange;

/// Default content type for an object that has none, matching S3.
pub const DEFAULT_CONTENT_TYPE: &str = "binary/octet-stream";

mod object_meta;
pub use object_meta::ObjectMeta;

mod put_options;
pub use put_options::PutOptions;

mod object_bytes;
pub use object_bytes::ObjectBytes;
