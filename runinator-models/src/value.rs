// runinator's own dynamic json-like value, used as the in-memory currency for dynamic state
// (workflow run blobs, node parameters/outputs, expression evaluation, broker payloads) instead of
// reaching for `serde_json::Value` directly. it implements serde's `Serialize`/`Deserialize`, so it
// flows transparently through the http edge, the database text columns, and the broker codec while
// staying byte-compatible json. `serde_json` remains the under-the-hood codec at the actual byte
// boundaries; this type owns the in-memory shape and ergonomics.

use std::collections::BTreeMap;
use std::collections::btree_map;
use std::fmt;

use serde::de::{self, Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::ser::{Serialize, SerializeMap, SerializeSeq, Serializer};

/// the reserved object key marking a value as an interpreted closure (a first-class lambda). a
/// closure value is `{ "$closure": { "params": [..], "body": <expr>, "env": {..} } }`. the tag lives
/// here so the type checker (which recognizes closure values) and the expression interpreter (which
/// builds and applies them) share one definition.
pub const CLOSURE_TAG: &str = "$closure";

mod value;
pub use self::value::Value;

mod n;
use self::n::N;

// value construction and inspection.

// number construction and inspection.

// Object-map API, mirroring the subset of `serde_json::Map` used across the workspace.

// indexing into a value by key or numeric position.

mod private {
    pub trait Sealed {}
    impl Sealed for usize {}
    impl Sealed for str {}
    impl Sealed for String {}
    impl<T> Sealed for &T where T: ?Sized + Sealed {}
}

/// types usable as an index into a [`Value`] via [`Value::get`]. read access only; a missing or
/// type-mismatched index yields `None` rather than panicking, so there is no fallible mutable
/// indexing operator. use [`Value::get_mut`] (or build the value explicitly) to mutate.

// equality against primitives, mirroring `serde_json::Value`'s comparison impls.

macro_rules! partial_eq_signed {
    ($($ty:ty),*) => {
        $(
            impl PartialEq<$ty> for Value {
                fn eq(&self, other: &$ty) -> bool {
                    self.as_i64() == Some(*other as i64)
                }
            }
        )*
    };
}

macro_rules! partial_eq_unsigned {
    ($($ty:ty),*) => {
        $(
            impl PartialEq<$ty> for Value {
                fn eq(&self, other: &$ty) -> bool {
                    self.as_u64() == Some(*other as u64)
                }
            }
        )*
    };
}

macro_rules! partial_eq_float {
    ($($ty:ty),*) => {
        $(
            impl PartialEq<$ty> for Value {
                fn eq(&self, other: &$ty) -> bool {
                    self.as_f64() == Some(*other as f64)
                }
            }
        )*
    };
}

partial_eq_signed!(i8, i16, i32, i64, isize);
partial_eq_unsigned!(u8, u16, u32, u64, usize);
partial_eq_float!(f32, f64);

// `From` conversions for ergonomic construction.

macro_rules! from_integer {
    ($($ty:ty => $ctor:expr),* $(,)?) => {
        $(
            impl From<$ty> for Number {
                fn from(value: $ty) -> Self {
                    let ctor: fn($ty) -> Number = $ctor;
                    ctor(value)
                }
            }

            impl From<$ty> for Value {
                fn from(value: $ty) -> Self {
                    Value::Number(Number::from(value))
                }
            }
        )*
    };
}

from_integer! {
    u8 => |value| Number(N::PosInt(value as u64)),
    u16 => |value| Number(N::PosInt(value as u64)),
    u32 => |value| Number(N::PosInt(value as u64)),
    u64 => |value| Number(N::PosInt(value)),
    usize => |value| Number(N::PosInt(value as u64)),
    i8 => |value| Number::from_i64(value as i64),
    i16 => |value| Number::from_i64(value as i64),
    i32 => |value| Number::from_i64(value as i64),
    i64 => Number::from_i64,
    isize => |value| Number::from_i64(value as i64),
}

// bridges to/from `serde_json` for the byte boundaries (database strings, plugin files) and tests.

// display renders compact json, matching `serde_json`'s `Display`.

// serialization: emit the same json shape `serde_json::Value` would.

// deserialization: accept any json value, mirroring `serde_json::Value`'s visitor.

/// build a [`Value`] with the same syntax as `serde_json::json!`.
#[macro_export]
macro_rules! json {
    ($($json:tt)+) => {
        $crate::value::Value::from($crate::__serde_json::json!($($json)+))
    };
}

mod number;
pub use number::Number;

mod map;
pub use map::Map;

mod index;
pub use index::Index;

mod value_visitor;
use value_visitor::ValueVisitor;

mod map_visitor;
use map_visitor::MapVisitor;

#[cfg(test)]
#[path = "value_overlay_tests.rs"]
mod overlay_tests;
