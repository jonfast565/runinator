use runinator_api::PipelineIngressRequest;
use runinator_models::{pipelines::Pipeline, value::Value};
use serde_json::{Map, json};
use uuid::Uuid;

#[derive(Debug)]
pub(crate) struct MissionLaunchForm {
    pipeline_id: Uuid,
    pipeline_name: String,
    scope: String,
    fields: Vec<serde_json::Value>,
    values: serde_json::Value,
    correlation_key: Option<String>,
    pub index: usize,
    pub buffer: String,
}

impl MissionLaunchForm {
    pub fn new(pipeline: &Pipeline) -> Result<Self, String> {
        let pipeline_id = pipeline
            .id
            .ok_or_else(|| "selected mission recipe has no id".to_string())?;
        let scope = pipeline
            .metadata
            .get("ingress")
            .and_then(|value| value.get("scope"))
            .and_then(Value::as_str)
            .filter(|value| value.starts_with("mission."))
            .ok_or_else(|| "selected pipeline is not a mission recipe".to_string())?
            .to_string();
        let fields = pipeline
            .metadata
            .get("mission_authoring")
            .and_then(|value| value.get("inputs"))
            .cloned()
            .map(serde_json::Value::from)
            .and_then(|value| value.as_array().cloned())
            .ok_or_else(|| "mission recipe has no typed input contract".to_string())?;
        Ok(Self {
            pipeline_id,
            pipeline_name: pipeline.name.clone(),
            scope,
            fields,
            values: serde_json::Value::Object(Map::new()),
            correlation_key: None,
            index: 0,
            buffer: String::new(),
        })
    }

    pub fn prompt(&self) -> String {
        if self.index == 0 {
            return format!(
                "{} · mission name (required): {}_",
                self.pipeline_name, self.buffer
            );
        }
        let field = &self.fields[self.index - 1];
        let label = field
            .get("label")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("input");
        let kind = field
            .get("kind")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("any");
        let required = field
            .get("required")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);
        format!(
            "{} · {label} ({kind}, {}): {}_",
            self.pipeline_name,
            if required { "required" } else { "optional" },
            self.buffer
        )
    }

    pub fn advance(&mut self) -> Result<bool, String> {
        if self.index == 0 {
            let value = self.buffer.trim();
            if value.is_empty() {
                return Err("a mission name is required".into());
            }
            self.correlation_key = Some(value.to_string());
        } else {
            let field = &self.fields[self.index - 1];
            let path = field
                .get("path")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let required = field
                .get("required")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let text = self.buffer.trim();
            let value = if text.is_empty() {
                field.get("defaultValue").cloned()
            } else {
                Some(parse_input(
                    text,
                    field.get("kind").and_then(serde_json::Value::as_str),
                )?)
            };
            if required && value.is_none() {
                return Err(format!("{path} is required"));
            }
            if let Some(value) = value {
                insert_path(&mut self.values, path, value)?;
            }
        }
        self.buffer.clear();
        self.index += 1;
        Ok(self.index > self.fields.len())
    }

    pub fn finish(mut self) -> Result<(Uuid, PipelineIngressRequest), String> {
        let correlation_key = self
            .correlation_key
            .take()
            .ok_or_else(|| "mission name is required".to_string())?;
        let payload = self
            .values
            .as_object_mut()
            .ok_or_else(|| "mission input must be an object".to_string())?;
        let mission = payload.entry("mission").or_insert_with(|| json!({}));
        let mission = mission
            .as_object_mut()
            .ok_or_else(|| "mission input must be an object".to_string())?;
        mission.insert("correlation_key".into(), correlation_key.clone().into());
        mission.insert("requested_by".into(), "runinator-tui".into());
        Ok((
            self.pipeline_id,
            PipelineIngressRequest {
                source: "runinator.mission".into(),
                event_id: Uuid::now_v7().to_string(),
                event_type: "start".into(),
                correlation_key,
                payload: Value::from(self.values),
                provenance: Value::from(json!({
                    "origin": "runinator-tui",
                    "mission_scope": self.scope,
                })),
            },
        ))
    }
}

fn parse_input(text: &str, kind: Option<&str>) -> Result<serde_json::Value, String> {
    match kind.unwrap_or("any") {
        "string" => Ok(text.into()),
        "integer" => text
            .parse::<i64>()
            .map(Into::into)
            .map_err(|_| "enter an integer".into()),
        "number" => text
            .parse::<f64>()
            .ok()
            .and_then(serde_json::Number::from_f64)
            .map(Into::into)
            .ok_or_else(|| "enter a finite number".into()),
        "boolean" => text
            .parse::<bool>()
            .map(Into::into)
            .map_err(|_| "enter true or false".into()),
        _ => serde_json::from_str(text).or_else(|_| Ok(text.into())),
    }
}

fn insert_path(
    root: &mut serde_json::Value,
    path: &str,
    value: serde_json::Value,
) -> Result<(), String> {
    let segments = path
        .split('.')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    let Some((last, parents)) = segments.split_last() else {
        return Err("mission input path is empty".into());
    };
    let mut current = root;
    for segment in parents {
        let object = current
            .as_object_mut()
            .ok_or_else(|| format!("{segment} is not an object"))?;
        current = object
            .entry((*segment).to_string())
            .or_insert_with(|| json!({}));
    }
    current
        .as_object_mut()
        .ok_or_else(|| "mission input is not an object".to_string())?
        .insert((*last).to_string(), value);
    Ok(())
}
