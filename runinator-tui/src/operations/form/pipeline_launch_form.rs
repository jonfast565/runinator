use super::*;

pub(crate) struct PipelineLaunchForm {
    pub(crate) pipeline_id: Uuid,
    pub(crate) name: String,
    pub(crate) fields: Vec<(String, serde_json::Value)>,
    pub(crate) values: serde_json::Map<String, serde_json::Value>,
    pub(crate) index: usize,
    pub(crate) buffer: String,
}

impl PipelineLaunchForm {
    pub(crate) fn new(pipeline: &runinator_models::pipelines::Pipeline) -> Result<Self, String> {
        let pipeline_id = pipeline.id.ok_or("selected pipeline has no id")?;
        let defaults: serde_json::Value = pipeline.defaults.default_parameters.clone().into();
        let values = match defaults {
            serde_json::Value::Null => serde_json::Map::new(),
            serde_json::Value::Object(values) => values,
            _ => {
                return Err(
                    "pipeline defaults must be a JSON object; use F2 advanced input".into(),
                );
            }
        };
        let fields = values
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        Ok(Self {
            pipeline_id,
            name: pipeline.name.clone(),
            fields,
            values,
            index: 0,
            buffer: String::new(),
        })
    }

    pub(crate) fn prompt(&self) -> String {
        let Some((key, default)) = self.fields.get(self.index) else {
            return format!("{} · press Enter to launch with defaults", self.name);
        };
        format!(
            "{} · {} [default {}]: {}_",
            self.name, key, default, self.buffer
        )
    }

    pub(crate) fn advance(&mut self) -> Result<bool, String> {
        let Some((key, default)) = self.fields.get(self.index) else {
            return Ok(true);
        };
        let input = self.buffer.trim();
        if !input.is_empty() {
            let value = if default.is_string() {
                serde_json::Value::String(input.to_string())
            } else {
                serde_json::from_str(input).map_err(|error| format!("{}: {error}", key))?
            };
            self.values.insert(key.clone(), value);
        }
        self.buffer.clear();
        self.index += 1;
        Ok(self.index >= self.fields.len())
    }

    pub(crate) fn finish(self) -> (Uuid, Value) {
        (
            self.pipeline_id,
            Value::from(serde_json::Value::Object(self.values)),
        )
    }
}

#[cfg(test)]
#[path = "pipeline_launch_form_tests.rs"]
mod tests;
