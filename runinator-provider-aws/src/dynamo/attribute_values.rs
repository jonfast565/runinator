use std::collections::{BTreeSet, HashMap};

use aws_sdk_dynamodb::{primitives::Blob, types::AttributeValue};
use runinator_data_export::data_export::TableData;
use runinator_platform::errors::SendableError;
use serde_json::{Map as JsonMap, Value as JsonValue};

use crate::errors::INVALID_ATTRIBUTE_VALUE;
use runinator_platform::errors::to_sendable;

pub(super) fn items_to_table_data(items: &[HashMap<String, AttributeValue>]) -> TableData {
    let mut headers = BTreeSet::new();
    for item in items {
        headers.extend(item.keys().cloned());
    }

    let headers_vec = headers.into_iter().collect::<Vec<_>>();
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let row = headers_vec
            .iter()
            .map(|key| {
                item.get(key)
                    .map(attribute_value_to_string)
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>();
        rows.push(row);
    }

    TableData::new(headers_vec, rows)
}

pub(super) fn convert_expression_attribute_values(
    raw: &HashMap<String, JsonValue>,
) -> Result<Option<HashMap<String, AttributeValue>>, SendableError> {
    if raw.is_empty() {
        return Ok(None);
    }

    convert_attribute_map(raw.iter()).map(Some)
}

pub(super) fn convert_partiql_parameters(
    raw: Option<&[JsonValue]>,
) -> Result<Option<Vec<AttributeValue>>, SendableError> {
    let Some(values) = raw else {
        return Ok(None);
    };

    if values.is_empty() {
        return Ok(None);
    }

    convert_attribute_list(values).map(Some)
}

fn json_to_attribute_value(value: &JsonValue) -> Result<AttributeValue, SendableError> {
    match value {
        JsonValue::String(s) => Ok(attr_string(s)),
        JsonValue::Number(number) => Ok(attr_number(number.to_string())),
        JsonValue::Bool(flag) => Ok(attr_bool(*flag)),
        JsonValue::Null => Ok(attr_null(true)),
        JsonValue::Array(values) => {
            let converted = convert_attribute_list(values)?;
            Ok(AttributeValue::L(converted))
        }
        JsonValue::Object(map) => object_to_attribute_value(map),
    }
}

fn object_to_attribute_value(
    map: &JsonMap<String, JsonValue>,
) -> Result<AttributeValue, SendableError> {
    let mut normalized = HashMap::new();
    for (key, value) in map {
        normalized.insert(key.to_ascii_uppercase(), value);
    }

    if let Some(raw) = normalized.get("S")
        && let Some(value) = raw.as_str()
    {
        return Ok(attr_string(value));
    }

    if let Some(raw) = normalized.get("N") {
        if let Some(value) = raw.as_str() {
            return Ok(attr_number(value));
        }
        if raw.is_number() {
            return Ok(attr_number(raw.to_string()));
        }
    }

    if let Some(raw) = normalized.get("BOOL")
        && let Some(value) = raw.as_bool()
    {
        return Ok(attr_bool(value));
    }

    if let Some(raw) = normalized.get("NULL")
        && let Some(value) = raw.as_bool()
    {
        return Ok(attr_null(value));
    }

    if let Some(raw) = normalized.get("B")
        && let Some(value) = raw.as_str()
    {
        let bytes = runinator_platform::encoding::base64_decode(value).map_err(to_sendable)?;
        return Ok(AttributeValue::B(Blob::new(bytes)));
    }

    if let Some(raw) = normalized.get("SS")
        && let Some(values) = raw.as_array()
    {
        let strings = values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .map(|s| s.to_string())
                    .ok_or_else(|| invalid_attribute_value("SS entries must be strings"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(AttributeValue::Ss(strings));
    }

    if let Some(raw) = normalized.get("NS")
        && let Some(values) = raw.as_array()
    {
        let numbers = values
            .iter()
            .map(|value| match value {
                JsonValue::String(s) => Ok(s.to_string()),
                JsonValue::Number(n) => Ok(n.to_string()),
                _ => Err(invalid_attribute_value(
                    "NS entries must be numeric strings",
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(AttributeValue::Ns(numbers));
    }

    if let Some(raw) = normalized.get("BS")
        && let Some(values) = raw.as_array()
    {
        let blobs = values
            .iter()
            .map(|value| {
                value
                    .as_str()
                    .ok_or_else(|| invalid_attribute_value("BS entries must be base64 strings"))
                    .and_then(|s| {
                        runinator_platform::encoding::base64_decode(s)
                            .map_err(to_sendable)
                            .map(Blob::new)
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(AttributeValue::Bs(blobs));
    }

    if let Some(raw) = normalized.get("L")
        && let Some(values) = raw.as_array()
    {
        let converted = convert_attribute_list(values)?;
        return Ok(AttributeValue::L(converted));
    }

    if let Some(raw) = normalized.get("M")
        && let Some(object) = raw.as_object()
    {
        return convert_attribute_map(object.iter()).map(AttributeValue::M);
    }

    convert_attribute_map(map.iter()).map(AttributeValue::M)
}

fn attribute_value_to_string(value: &AttributeValue) -> String {
    match attribute_value_to_json(value) {
        JsonValue::String(s) => s,
        other => other.to_string(),
    }
}

fn attribute_value_to_json(value: &AttributeValue) -> JsonValue {
    if let Ok(text) = value.as_s() {
        return JsonValue::String(text.to_string());
    }
    if let Ok(number) = value.as_n() {
        return JsonValue::String(number.to_string());
    }
    if let Ok(flag) = value.as_bool() {
        return JsonValue::Bool(*flag);
    }
    if value.as_null().copied().unwrap_or(false) {
        return JsonValue::Null;
    }
    if let Ok(blob) = value.as_b() {
        return JsonValue::String(runinator_platform::encoding::base64_encode(blob.as_ref()));
    }
    if let Ok(values) = value.as_ss() {
        return JsonValue::Array(
            values
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        );
    }
    if let Ok(values) = value.as_ns() {
        return JsonValue::Array(
            values
                .iter()
                .map(|s| JsonValue::String(s.clone()))
                .collect(),
        );
    }
    if let Ok(values) = value.as_bs() {
        return JsonValue::Array(
            values
                .iter()
                .map(|blob| {
                    JsonValue::String(runinator_platform::encoding::base64_encode(blob.as_ref()))
                })
                .collect(),
        );
    }
    if let Ok(values) = value.as_l() {
        return JsonValue::Array(values.iter().map(attribute_value_to_json).collect());
    }
    if let Ok(map) = value.as_m() {
        let mut json_map = JsonMap::new();
        for (key, attr) in map {
            json_map.insert(key.clone(), attribute_value_to_json(attr));
        }
        return JsonValue::Object(json_map);
    }

    JsonValue::Null
}

fn convert_attribute_list(values: &[JsonValue]) -> Result<Vec<AttributeValue>, SendableError> {
    values.iter().map(json_to_attribute_value).collect()
}

fn convert_attribute_map<'a>(
    entries: impl IntoIterator<Item = (&'a String, &'a JsonValue)>,
) -> Result<HashMap<String, AttributeValue>, SendableError> {
    let mut converted = HashMap::new();
    for (key, value) in entries {
        converted.insert(key.clone(), json_to_attribute_value(value)?);
    }
    Ok(converted)
}

fn attr_string(value: impl Into<String>) -> AttributeValue {
    AttributeValue::S(value.into())
}

fn attr_number(value: impl Into<String>) -> AttributeValue {
    AttributeValue::N(value.into())
}

fn attr_bool(value: bool) -> AttributeValue {
    AttributeValue::Bool(value)
}

fn attr_null(value: bool) -> AttributeValue {
    AttributeValue::Null(value)
}

fn invalid_attribute_value(message: impl Into<String>) -> SendableError {
    INVALID_ATTRIBUTE_VALUE.error(message.into())
}

#[cfg(test)]
#[path = "attribute_values_tests.rs"]
mod tests;
