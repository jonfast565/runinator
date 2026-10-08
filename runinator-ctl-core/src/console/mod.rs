//! The portable command-console language used by native and browser front ends.

pub mod catalog;

use std::collections::BTreeMap;

use clap::{CommandFactory, Parser};
use serde::Serialize;

use crate::cli::Commands;

pub use catalog::{CommandEntry, MetaCommand};

pub fn catalog() -> &'static [CommandEntry] {
    catalog::catalog()
}

pub fn command_specs() -> Vec<CommandSpec> {
    catalog()
        .iter()
        .map(|entry| CommandSpec {
            path: entry.path.clone(),
            usage: entry.usage.clone(),
            summary: entry.summary.clone(),
            console_local: entry.console_local,
            arguments: catalog::arguments(&entry.path)
                .into_iter()
                .map(|(label, help)| ArgumentSpec { label, help })
                .collect(),
        })
        .collect()
}

pub fn scan(line: &str) -> Result<Vec<Token>, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut start = None;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    for (at, character) in line.char_indices() {
        if escaped {
            current.push(character);
            escaped = false;
            continue;
        }
        if character == '\\' && quote != Some('\'') {
            escaped = true;
            start.get_or_insert(at);
            continue;
        }
        match quote {
            Some(open) if character == open => quote = None,
            Some(_) => current.push(character),
            None if matches!(character, '\'' | '"') => {
                quote = Some(character);
                start.get_or_insert(at);
            }
            None if character.is_whitespace() => {
                if let Some(from) = start.take() {
                    tokens.push(Token {
                        text: std::mem::take(&mut current),
                        raw: line[from..at].to_string(),
                    });
                }
            }
            None => {
                current.push(character);
                start.get_or_insert(at);
            }
        }
    }
    if quote.is_some() {
        return Err("unterminated quote".to_string());
    }
    if escaped {
        return Err("line ends with a dangling backslash".to_string());
    }
    if let Some(from) = start {
        tokens.push(Token {
            text: current,
            raw: line[from..].to_string(),
        });
    }
    Ok(tokens)
}

pub fn tokenize(line: &str) -> Result<Vec<String>, String> {
    Ok(scan(line)?.into_iter().map(|token| token.text).collect())
}

pub fn parse_arguments(tokens: &[Token], booleans: &[&str]) -> Arguments {
    let mut parsed = Arguments::default();
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index].text;
        index += 1;
        let Some(body) = token.strip_prefix("--") else {
            parsed.args.push(token.clone());
            parsed.raw_args.push(tokens[index - 1].raw.clone());
            continue;
        };
        if body.is_empty() {
            continue;
        }
        if let Some((name, value)) = body.split_once('=') {
            parsed
                .flags
                .entry(name.to_string())
                .or_default()
                .push(value.to_string());
            continue;
        }
        let next = tokens.get(index);
        let boolean = body == "json"
            || booleans.contains(&body)
            || next.is_none()
            || next.is_some_and(|token| token.text.starts_with("--"));
        if boolean {
            if !parsed.switches.iter().any(|candidate| candidate == body) {
                parsed.switches.push(body.to_string());
            }
            continue;
        }
        parsed
            .flags
            .entry(body.to_string())
            .or_default()
            .push(tokens[index].text.clone());
        index += 1;
    }
    parsed
}

pub fn parse(tokens: &[String]) -> Result<ReplCommand, String> {
    ReplCommand::try_parse_from(tokens).map_err(|error| error.render().to_string())
}

pub fn parse_line(line: &str) -> Result<ParsedLine, String> {
    let body = line.trim().trim_start_matches(':');
    let tokens = scan(body)?;
    if tokens.is_empty() {
        return Ok(ParsedLine::Empty);
    }
    let words: Vec<String> = tokens.iter().map(|token| token.text.clone()).collect();
    let Some(entry) = match_entry(&words) else {
        return Err(unknown_command(&words[0]));
    };
    if !entry.console_local {
        parse(&words)?;
    }
    let booleans: Vec<String> = if let Some(meta) = catalog::match_meta(&words) {
        meta.booleans
            .iter()
            .map(|value| (*value).to_string())
            .collect()
    } else {
        catalog::flag_names(&entry.path)
            .into_iter()
            .filter(|flag| !catalog::flag_takes_value(&entry.path, flag))
            .map(|flag| flag.trim_start_matches('-').to_string())
            .collect()
    };
    let boolean_refs: Vec<&str> = booleans.iter().map(String::as_str).collect();
    let arguments = parse_arguments(&tokens[entry.path.len()..], &boolean_refs);
    let json = arguments.is_set("json");
    Ok(ParsedLine::Command {
        path: entry.path.clone(),
        args: arguments.args,
        raw_args: arguments.raw_args,
        flags: arguments.flags,
        switches: arguments.switches,
        json,
        console_local: entry.console_local,
    })
}

fn match_entry(tokens: &[String]) -> Option<&'static CommandEntry> {
    catalog()
        .iter()
        .filter(|entry| tokens.starts_with(&entry.path))
        .max_by_key(|entry| entry.path.len())
}

pub fn unknown_command(word: &str) -> String {
    let mut message = format!("unknown console command '{word}'");
    if let Some(nearest) = nearest_command(word) {
        message.push_str(&format!("; did you mean ':{nearest}'?"));
    }
    message.push_str(" try :help");
    message
}

fn nearest_command(word: &str) -> Option<String> {
    let limit = 1 + word.chars().count() / 3;
    first_words()
        .into_iter()
        .map(|candidate| (edit_distance(word, &candidate), candidate))
        .filter(|(distance, _)| *distance <= limit)
        .min_by(|left, right| left.0.cmp(&right.0).then_with(|| left.1.cmp(&right.1)))
        .map(|(_, candidate)| candidate)
}

fn edit_distance(left: &str, right: &str) -> usize {
    let right: Vec<char> = right.chars().collect();
    let mut previous: Vec<usize> = (0..=right.len()).collect();
    let mut current = vec![0; right.len() + 1];
    for (row, from) in left.chars().enumerate() {
        current[0] = row + 1;
        for (column, to) in right.iter().enumerate() {
            let cost = usize::from(from != *to);
            current[column + 1] = (previous[column] + cost)
                .min(previous[column + 1] + 1)
                .min(current[column] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[right.len()]
}

pub fn is_submittable(source: &str) -> bool {
    let trimmed = source.trim();
    !trimmed.is_empty()
        && (trimmed.starts_with(':') || (is_balanced(source) && !source.trim_end().ends_with('\\')))
}

pub fn is_balanced(source: &str) -> bool {
    let mut stack = Vec::new();
    let mut quote = None;
    let mut escaped = false;
    for character in source.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if character == '\\' {
            escaped = true;
            continue;
        }
        if let Some(open) = quote {
            if character == open {
                quote = None;
            }
            continue;
        }
        if matches!(character, '\'' | '"') {
            quote = Some(character);
            continue;
        }
        match character {
            '{' | '[' | '(' => stack.push(character),
            '}' if stack.last() == Some(&'{') => {
                stack.pop();
            }
            ']' if stack.last() == Some(&'[') => {
                stack.pop();
            }
            ')' if stack.last() == Some(&'(') => {
                stack.pop();
            }
            _ => {}
        }
    }
    quote.is_none() && stack.is_empty()
}

fn first_words() -> Vec<String> {
    let mut words: Vec<String> = catalog()
        .iter()
        .filter_map(|entry| entry.path.first().cloned())
        .collect();
    words.sort();
    words.dedup();
    words
}

pub fn command_names() -> Vec<String> {
    ReplCommand::command()
        .get_subcommands()
        .map(|subcommand| subcommand.get_name().to_string())
        .collect()
}

#[cfg(test)]
#[path = "console_tests.rs"]
mod tests;

mod repl_command;
pub use repl_command::ReplCommand;

mod token;
pub use token::Token;

mod arguments;
pub use arguments::Arguments;

mod completion;
pub use completion::{Completion, complete};

mod argument_spec;
pub use argument_spec::ArgumentSpec;

mod command_spec;
pub use command_spec::CommandSpec;

mod parsed_line;
pub use parsed_line::ParsedLine;
