#[allow(unused_imports)]
use super::*;

/// a string's parsed content and its authored delimiter form.
#[derive(Debug, Clone, PartialEq)]
pub struct StringLiteral {
    pub style: StringStyle,
    pub parts: Vec<StrPart>,
}

impl StringLiteral {
    /// concatenate literal parts, rejecting interpolation.
    pub(crate) fn literal_text(&self) -> Option<String> {
        let mut text = String::new();
        for part in &self.parts {
            let StrPart::Lit(literal) = part else {
                return None;
            };
            text.push_str(literal);
        }
        Some(text)
    }

    pub fn quoted(parts: Vec<StrPart>) -> Self {
        Self {
            style: StringStyle::Quoted,
            parts,
        }
    }

    pub fn literal(text: impl Into<String>) -> Self {
        Self::quoted(vec![StrPart::Lit(text.into())])
    }
}

#[cfg(test)]
#[path = "string_literal_tests.rs"]
mod string_literal_tests;
