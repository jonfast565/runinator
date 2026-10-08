//! Text operations with explicit byte and character limits.
/// truncates at the last UTF-8 boundary at or before the byte limit.
pub fn truncate_bytes(value: &mut String, max_bytes: usize) {
    let end = prefix_bytes(value, max_bytes).len();
    value.truncate(end);
}
/// Borrows the longest UTF-8 prefix within a byte budget.
pub fn prefix_bytes(value: &str, max_bytes: usize) -> &str {
    let mut end = value.len().min(max_bytes);
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    &value[..end]
}
/// Appends without exceeding the total byte budget or splitting Unicode.
pub fn append_bounded(output: &mut String, value: &str, max_bytes: usize) {
    output.push_str(prefix_bytes(value, max_bytes.saturating_sub(output.len())));
}

pub fn sanitize_file_stem(input: &str) -> String {
    let mut sanitized = input
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ if character.is_control() => '_',
            _ => character,
        })
        .collect::<String>();

    sanitized = sanitized
        .trim()
        .trim_matches('.')
        .trim_matches('\'')
        .to_string();

    if sanitized.len() > 120 {
        truncate_bytes(&mut sanitized, 120);
    }
    sanitized
}

pub fn truncate(value: &str, max_chars: usize) -> String {
    if value.chars().count() <= max_chars {
        return value.into();
    }

    let mut out = value
        .chars()
        .take(max_chars.saturating_sub(3))
        .collect::<String>();
    out.push_str("...");
    out
}

#[cfg(test)]
#[path = "strings_tests.rs"]
mod tests;

pub fn replace_disallowed(
    value: &str,
    allowed: impl Fn(char) -> bool,
    replacement: char,
) -> String {
    value
        .chars()
        .map(|character| {
            if allowed(character) {
                character
            } else {
                replacement
            }
        })
        .collect()
}

/// Displays a command for diagnostics, without shell quoting or execution.
pub fn command_text(program: &str, args: &[impl AsRef<str>]) -> String {
    let mut text = program.to_owned();
    for arg in args {
        text.push(' ');
        text.push_str(arg.as_ref());
    }
    text
}
