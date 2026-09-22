use super::{
    EditorField, FormAction, FormSubmission, LaunchForm, MissionLaunchForm, PipelineLaunchForm,
};
use crate::operations::ScheduleEntry;
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem},
};
use runinator_models::{
    schedules::{ScheduleRecurrence, ScheduleSpec},
    types::RuninatorType,
    value::Value,
};

pub(crate) struct FormEditor {
    title: String,
    fields: Vec<EditorField>,
    pub(super) selected: usize,
    action: FormAction,
}

impl FormEditor {
    pub(crate) fn workflow(form: LaunchForm) -> Self {
        let mut fields = vec![EditorField {
            label: "Run name".into(),
            hint: "optional".into(),
            value: String::new(),
            placeholder: String::new(),
            boolean: false,
        }];
        fields.extend(form.fields.iter().map(|field| {
            EditorField {
                label: if field.path.is_empty() {
                    "Input".into()
                } else {
                    field.path.join(".")
                },
                hint: format!(
                    "{} · {}",
                    field.ty.describe(),
                    if field.required {
                        "required"
                    } else {
                        "optional"
                    }
                ),
                value: String::new(),
                placeholder: field
                    .default
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                boolean: matches!(field.ty, RuninatorType::Boolean),
            }
        }));
        Self {
            title: format!("Launch workflow · {}", form.workflow_name),
            fields,
            selected: 0,
            action: FormAction::Workflow(form),
        }
    }

    pub(crate) fn pipeline(form: PipelineLaunchForm) -> Self {
        let fields = form
            .fields
            .iter()
            .map(|(name, default)| EditorField {
                label: name.clone(),
                hint: format!(
                    "{} · optional",
                    match default {
                        serde_json::Value::Bool(_) => "boolean",
                        serde_json::Value::Number(_) => "number",
                        serde_json::Value::String(_) => "string",
                        serde_json::Value::Array(_) => "array",
                        serde_json::Value::Object(_) => "object",
                        serde_json::Value::Null => "JSON",
                    }
                ),
                value: String::new(),
                placeholder: default.to_string(),
                boolean: default.is_boolean(),
            })
            .collect();
        Self {
            title: format!("Launch pipeline · {}", form.name),
            fields,
            selected: 0,
            action: FormAction::Pipeline(form),
        }
    }

    pub(crate) fn mission(form: MissionLaunchForm) -> Self {
        let mut fields = vec![EditorField {
            label: "Mission name".into(),
            hint: "required".into(),
            value: String::new(),
            placeholder: String::new(),
            boolean: false,
        }];
        fields.extend(form.fields.iter().map(|field| {
            let kind = field
                .get("kind")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("any");
            EditorField {
                label: field
                    .get("label")
                    .and_then(serde_json::Value::as_str)
                    .or_else(|| field.get("path").and_then(serde_json::Value::as_str))
                    .unwrap_or("Input")
                    .into(),
                hint: format!(
                    "{kind} · {}",
                    if field
                        .get("required")
                        .and_then(serde_json::Value::as_bool)
                        .unwrap_or(false)
                    {
                        "required"
                    } else {
                        "optional"
                    }
                ),
                value: String::new(),
                placeholder: field
                    .get("defaultValue")
                    .map(ToString::to_string)
                    .unwrap_or_default(),
                boolean: kind == "boolean",
            }
        }));
        Self {
            title: format!("Start mission · {}", form.pipeline_name),
            fields,
            selected: 0,
            action: FormAction::Mission(form),
        }
    }

    pub(crate) fn schedule(original: Option<ScheduleEntry>) -> Self {
        let (pipeline, owner_id, expression, timezone) = match &original {
            Some(entry) => {
                let configuration = match entry {
                    ScheduleEntry::Workflow(trigger) => &trigger.configuration,
                    ScheduleEntry::Pipeline(trigger) => &trigger.configuration,
                };
                let schedule = configuration.get("schedule");
                let expression = schedule
                    .and_then(|value| value.get("recurrence"))
                    .and_then(|value| value.get("expression"))
                    .and_then(Value::as_str)
                    .or_else(|| configuration.get("cron").and_then(Value::as_str))
                    .unwrap_or("");
                let timezone = schedule
                    .and_then(|value| value.get("timezone"))
                    .and_then(Value::as_str)
                    .unwrap_or("UTC");
                (
                    matches!(entry, ScheduleEntry::Pipeline(_)),
                    Some(entry.owner_id()),
                    expression.to_string(),
                    timezone.to_string(),
                )
            }
            None => (false, None, String::new(), "UTC".into()),
        };
        let mut fields = Vec::new();
        if original.is_none() {
            fields.push(EditorField {
                label: "Workflow or pipeline".into(),
                hint: "name or UUID · required".into(),
                value: String::new(),
                placeholder: String::new(),
                boolean: false,
            });
        }
        fields.push(EditorField {
            label: "Cron expression".into(),
            hint: "required".into(),
            value: expression,
            placeholder: "0 * * * *".into(),
            boolean: false,
        });
        fields.push(EditorField {
            label: "Timezone".into(),
            hint: "IANA name · required".into(),
            value: timezone,
            placeholder: "UTC".into(),
            boolean: false,
        });
        Self {
            title: if original.is_some() {
                "Edit cron trigger".into()
            } else {
                "Create cron trigger".into()
            },
            fields,
            selected: 0,
            action: FormAction::Schedule {
                pipeline,
                owner_id,
                original,
            },
        }
    }

    pub(crate) fn move_next(&mut self) {
        self.selected = (self.selected + 1).min(self.fields.len());
    }
    pub(crate) fn move_previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
    }
    pub(crate) fn insert(&mut self, character: char) {
        if let Some(field) = self.fields.get_mut(self.selected) {
            field.value.push(character);
        }
    }
    pub(crate) fn backspace(&mut self) {
        if let Some(field) = self.fields.get_mut(self.selected) {
            field.value.pop();
        }
    }
    pub(crate) fn toggle_boolean(&mut self) -> bool {
        if let Some(field) = self.fields.get_mut(self.selected)
            && field.boolean
        {
            field.value = if field.value == "true" {
                "false".into()
            } else {
                "true".into()
            };
            return true;
        }
        false
    }
    pub(crate) fn at_submit(&self) -> bool {
        self.selected == self.fields.len()
    }

    pub(crate) fn submit(&mut self) -> Result<FormSubmission, String> {
        match self.action.clone() {
            FormAction::Workflow(mut form) => {
                for (index, field) in self.fields.iter().enumerate() {
                    form.buffer = field.value.clone();
                    if let Err(error) = form.advance() {
                        self.selected = index;
                        return Err(error);
                    }
                }
                if let Err(error) = form.clone().finish() {
                    self.selected = 1.min(self.fields.len());
                    return Err(error);
                }
                Ok(FormSubmission::Workflow(form))
            }
            FormAction::Pipeline(mut form) => {
                for (index, field) in self.fields.iter().enumerate() {
                    form.buffer = field.value.clone();
                    if let Err(error) = form.advance() {
                        self.selected = index;
                        return Err(error);
                    }
                }
                if self.fields.is_empty() {
                    form.advance()?;
                }
                Ok(FormSubmission::Pipeline(form))
            }
            FormAction::Mission(mut form) => {
                for (index, field) in self.fields.iter().enumerate() {
                    form.buffer = field.value.clone();
                    if let Err(error) = form.advance() {
                        self.selected = index;
                        return Err(error);
                    }
                }
                form.clone().finish()?;
                Ok(FormSubmission::Mission(form))
            }
            FormAction::Schedule {
                pipeline,
                owner_id,
                original,
            } => {
                let offset = usize::from(original.is_none());
                let owner = (offset == 1).then(|| self.fields[0].value.trim().to_string());
                if owner.as_ref().is_some_and(String::is_empty) {
                    self.selected = 0;
                    return Err("choose a workflow or pipeline".into());
                }
                let expression = self.fields[offset].value.trim().to_string();
                let timezone = self.fields[offset + 1].value.trim().to_string();
                let schedule = ScheduleSpec {
                    recurrence: ScheduleRecurrence::Cron {
                        expression: expression.clone(),
                    },
                    timezone: timezone.clone(),
                    duration_seconds: 0,
                };
                if let Err(error) = runinator_scheduling::validate(&schedule) {
                    self.selected = if error.to_string().contains("timezone") {
                        offset + 1
                    } else {
                        offset
                    };
                    return Err(format!("invalid schedule: {error}"));
                }
                Ok(FormSubmission::Schedule {
                    owner,
                    pipeline,
                    owner_id,
                    original,
                    expression,
                    timezone,
                })
            }
        }
    }

    pub(crate) fn draw(&self, frame: &mut Frame, area: Rect) {
        let visible = usize::from(area.height.saturating_sub(2)).max(1);
        let start = self.selected.saturating_sub(visible.saturating_sub(1));
        let rows = self
            .fields
            .iter()
            .enumerate()
            .map(|(index, field)| {
                let value = if field.value.is_empty() {
                    if field.placeholder.is_empty() {
                        "[empty]".into()
                    } else {
                        format!("[default: {}]", field.placeholder)
                    }
                } else {
                    field.value.clone()
                };
                let marker = if self.selected == index { "› " } else { "  " };
                let text = format!(
                    "{marker}{} ({})  {}{}",
                    field.label,
                    field.hint,
                    value,
                    if self.selected == index { "_" } else { "" }
                );
                ListItem::new(text).style(if self.selected == index {
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                })
            })
            .chain(std::iter::once(
                ListItem::new(if self.at_submit() {
                    "› [ Submit ]"
                } else {
                    "  [ Submit ]"
                })
                .style(if self.at_submit() {
                    Style::default()
                        .fg(Color::Green)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default()
                }),
            ))
            .skip(start)
            .take(visible)
            .collect::<Vec<_>>();
        frame.render_widget(
            List::new(rows).block(Block::default().borders(Borders::ALL).title(format!(
                " {} · {}/{} ",
                self.title,
                self.selected.min(self.fields.len()) + 1,
                self.fields.len() + 1
            ))),
            area,
        );
    }
}

#[cfg(test)]
#[path = "form_editor_tests.rs"]
mod tests;
