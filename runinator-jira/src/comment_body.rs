use serde_json::Value;

/// Render an Atlassian Document Format value as readable plain text.
pub fn render_comment_body(body: Option<&Value>) -> String {
    let Some(node @ Value::Object(_)) = body else {
        return String::new();
    };
    let mut output = String::new();
    walk_adf(node, &mut output);
    collapse_blank_lines(&output)
}

fn walk_adf(node: &Value, output: &mut String) {
    let node_type = node.get("type").and_then(Value::as_str).unwrap_or_default();
    match node_type {
        "text" => {
            output.push_str(node.get("text").and_then(Value::as_str).unwrap_or_default());
            return;
        }
        "hardBreak" => {
            output.push('\n');
            return;
        }
        "media" | "mediaInline" => {
            let alt = node
                .pointer("/attrs/alt")
                .or_else(|| node.pointer("/attrs/__fileName"))
                .and_then(Value::as_str)
                .unwrap_or("image");
            output.push_str(&format!("[image: {alt}]"));
            return;
        }
        "mention" => {
            output.push_str(
                node.pointer("/attrs/text")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            return;
        }
        "listItem" => output.push_str("- "),
        _ => {}
    }
    if let Some(children) = node.get("content").and_then(Value::as_array) {
        for child in children {
            walk_adf(child, output);
        }
    }
    if matches!(
        node_type,
        "paragraph" | "heading" | "blockquote" | "listItem" | "mediaSingle" | "codeBlock" | "rule"
    ) {
        output.push('\n');
    }
}

fn collapse_blank_lines(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    let mut newline_run = 0;
    for character in value.chars() {
        if character == '\n' {
            newline_run += 1;
            if newline_run <= 2 {
                output.push(character);
            }
        } else {
            newline_run = 0;
            output.push(character);
        }
    }
    output.trim().to_string()
}

#[cfg(test)]
#[path = "comment_body_tests.rs"]
mod tests;
