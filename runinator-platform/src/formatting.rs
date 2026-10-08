use serde::Serialize;
use serde_json::Value;

pub fn value_table<T: Serialize>(value: &T) -> Result<String, serde_json::Error> {
    Ok(json_value_table(&serde_json::to_value(value)?))
}

pub fn json_value_table(value: &Value) -> String {
    match value {
        Value::Object(fields) => table(
            &["field", "value"],
            &fields
                .iter()
                .map(|(field, value)| vec![field.clone(), json_cell(value)])
                .collect::<Vec<_>>(),
        ),
        Value::Array(items) if !items.is_empty() && items.iter().all(Value::is_object) => {
            object_list_table(items)
        }
        Value::Array(items) => table(
            &["value"],
            &items
                .iter()
                .map(|item| vec![json_cell(item)])
                .collect::<Vec<_>>(),
        ),
        value => table(&["value"], &[vec![json_cell(value)]]),
    }
}

fn object_list_table(items: &[Value]) -> String {
    let mut columns = Vec::new();
    for item in items {
        let Some(fields) = item.as_object() else {
            continue;
        };
        for field in fields.keys() {
            if !columns.contains(field) {
                columns.push(field.clone());
            }
        }
    }
    let rows = items
        .iter()
        .filter_map(Value::as_object)
        .map(|fields| {
            columns
                .iter()
                .map(|column| {
                    fields
                        .get(column)
                        .map(json_cell)
                        .unwrap_or_else(|| "-".into())
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    table(
        &columns.iter().map(String::as_str).collect::<Vec<_>>(),
        &rows,
    )
}

fn json_cell(value: &Value) -> String {
    match value {
        Value::Null => "-".into(),
        Value::String(value) => value.clone(),
        value => value.to_string(),
    }
}

pub fn table(columns: &[&str], rows: &[Vec<String>]) -> String {
    let widths = column_widths(columns, rows);
    let mut text = String::new();
    text.push_str(&join_row(
        &columns
            .iter()
            .map(|column| column.to_string())
            .collect::<Vec<_>>(),
        &widths,
    ));
    for row in rows {
        text.push_str(&join_row(row, &widths));
    }
    text
}

fn column_widths(columns: &[&str], rows: &[Vec<String>]) -> Vec<usize> {
    let mut widths: Vec<usize> = columns
        .iter()
        .map(|column| column.chars().count())
        .collect();
    for row in rows {
        for (index, value) in row.iter().enumerate() {
            let width = value.chars().count();
            match widths.get_mut(index) {
                Some(current) => *current = (*current).max(width),
                None => widths.push(width),
            }
        }
    }
    widths
}

fn join_row(row: &[String], widths: &[usize]) -> String {
    let last = row.len().saturating_sub(1);
    let mut line = String::new();
    for (index, value) in row.iter().enumerate() {
        if index == last {
            line.push_str(value.trim_end());
            break;
        }
        let pad = widths
            .get(index)
            .copied()
            .unwrap_or(0)
            .saturating_sub(value.chars().count());
        line.push_str(value);
        line.push_str(&" ".repeat(pad + 2));
    }
    line.push('\n');
    line
}

#[cfg(test)]
#[path = "formatting_tests.rs"]
mod tests;

/// Formats binary-scaled values with caller-selected labels, spacing, and precision.
pub fn format_bytes(
    value: f64,
    units: &[&str],
    separator: &str,
    precision: usize,
    unscaled_precision: usize,
) -> String {
    let mut value = value.max(0.0);
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    let precision = if unit == 0 {
        unscaled_precision
    } else {
        precision
    };
    format!(
        "{value:.precision$}{separator}{}",
        units.get(unit).copied().unwrap_or_default()
    )
}
