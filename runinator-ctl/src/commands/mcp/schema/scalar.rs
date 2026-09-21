use super::*;

/// what one value of an argument is, for the json type it gets.
///
/// clap parses `--limit` into an `i64`, and a schema that called it a string would have a strict
/// client quoting the number — or refusing the call. the parser is the only place the rust type
/// survives to runtime, so it is read from there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scalar {
    Text,
    Integer,
    Number,
    /// a UUID, which is a string with a format worth naming.
    Uuid,
}

impl Scalar {
    pub(super) fn json_type(self) -> &'static str {
        match self {
            Scalar::Integer => "integer",
            Scalar::Number => "number",
            Scalar::Text | Scalar::Uuid => "string",
        }
    }

    /// what clap's value parser says the argument is.
    ///
    /// Read the parser's rendering. A derived `Uuid` or `i64` field appears there by type;
    /// everything else stays a string, matching command-line input.
    pub(super) fn of(argument: &Arg) -> Self {
        let parser = format!("{:?}", argument.get_value_parser());
        if parser.contains("uuid") {
            return Scalar::Uuid;
        }
        if ["i64", "u64", "i32", "u32", "i16", "u16", "usize", "isize"]
            .iter()
            .any(|name| parser.contains(name))
        {
            return Scalar::Integer;
        }
        match parser.contains("f64") || parser.contains("f32") {
            true => Scalar::Number,
            false => Scalar::Text,
        }
    }
}
