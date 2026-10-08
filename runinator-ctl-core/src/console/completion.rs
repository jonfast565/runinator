use super::{catalog, match_entry, tokenize};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Completion {
    pub start: usize,
    pub options: Vec<String>,
    pub hint: Option<String>,
}

pub fn complete(line: &str) -> Completion {
    let trimmed = line.trim_start();
    if !trimmed.starts_with(':') {
        return Completion {
            start: line.len(),
            options: Vec::new(),
            hint: None,
        };
    }
    let body_start = line.len() - trimmed.len() + 1;
    let body = &line[body_start..];
    let (prefix, start) = match body.rfind(char::is_whitespace) {
        Some(at) => (&body[at + 1..], body_start + at + 1),
        None => (body, body_start),
    };
    let typed = tokenize(&body[..start - body_start]).unwrap_or_default();
    let (options, hint) = candidates(&typed, prefix);
    Completion {
        start,
        options: matching(options, prefix),
        hint,
    }
}

fn candidates(typed: &[String], prefix: &str) -> (Vec<String>, Option<String>) {
    if let Some(flag) = pending_flag(typed) {
        let path = command_path(typed);
        let values = catalog::flag_values(&path, &flag);
        if !values.is_empty() {
            return (values, None);
        }
        if !prefix.starts_with("--") {
            return (Vec::new(), catalog::flag_hint(&path, &flag).map(describe));
        }
    }
    if prefix.starts_with("--") {
        return (flag_names(typed), None);
    }
    let mut words = Vec::new();
    for entry in catalog() {
        let aligns = entry
            .path
            .iter()
            .take(typed.len())
            .enumerate()
            .all(|(index, word)| typed[index] == *word);
        if !aligns {
            continue;
        }
        let Some(next) = entry.path.get(typed.len()) else {
            continue;
        };
        words.push(next.clone());
    }
    if !words.is_empty() {
        return (words, None);
    }
    let path = command_path(typed);
    let position = typed.len().saturating_sub(path.len());
    let values = catalog::positional_values(&path, position);
    if !values.is_empty() {
        return (values, None);
    }
    (Vec::new(), value_hint(typed, &path, position))
}

fn command_path(typed: &[String]) -> Vec<String> {
    match_entry(typed)
        .map(|entry| entry.path.clone())
        .unwrap_or_default()
}

fn value_hint(typed: &[String], path: &[String], position: usize) -> Option<String> {
    if let Some(meta) = catalog::match_meta(typed) {
        let hint = meta.hint.trim();
        return (!hint.is_empty() && position == 0).then(|| hint.to_string());
    }
    catalog::positional_hint(path, position).map(describe)
}

fn describe((label, help): (String, String)) -> String {
    if help.is_empty() {
        label
    } else {
        format!("{label}  {help}")
    }
}

fn pending_flag(typed: &[String]) -> Option<String> {
    let last = typed.last()?;
    let name = last.strip_prefix("--")?;
    if name.is_empty() || name.contains('=') {
        return None;
    }
    let path = command_path(typed);
    catalog::flag_takes_value(&path, name).then(|| name.to_string())
}

fn flag_names(typed: &[String]) -> Vec<String> {
    let mut names = catalog::flag_names(&command_path(typed));
    names.push("--json".to_string());
    names
}

fn matching(mut names: Vec<String>, prefix: &str) -> Vec<String> {
    names.retain(|name| name.starts_with(prefix));
    names.sort();
    names.dedup();
    names
}
