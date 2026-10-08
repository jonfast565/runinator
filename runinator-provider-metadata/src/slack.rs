#![allow(unused_imports)]
use runinator_models::json;
use runinator_models::orchestration::DeliverySemantics;
use runinator_models::providers::*;
use runinator_models::types::RuninatorField;
use runinator_models::value::Value;

pub fn metadata() -> ProviderMetadata {
    let mut actions = vec![
            ActionMetadata::new("send_message", "Send a Slack message")
                .with_parameters(vec![
                    token_param(),
                    ParameterMetadata::required("channel", RuninatorType::String),
                    ParameterMetadata::required("text", RuninatorType::String),
                    ParameterMetadata::optional("team_id", RuninatorType::String)
                        .with_description("Slack workspace id retained in the delivery receipt for inbound thread correlation."),
                    ParameterMetadata::optional(
                        "attachments",
                        RuninatorType::array(attachment_type()),
                    )
                    .with_description("Slack attachment array (typed)."),
                    ParameterMetadata::optional(
                        "blocks",
                        RuninatorType::array(RuninatorType::map(RuninatorType::Any)),
                    )
                    .with_description("Slack block kit array."),
                    ParameterMetadata::optional("thread_ts", RuninatorType::String),
                    ParameterMetadata::optional("mrkdwn", RuninatorType::Boolean),
                    ParameterMetadata::optional("unfurl_links", RuninatorType::Boolean),
                    ParameterMetadata::optional("unfurl_media", RuninatorType::Boolean),
                ])
                .with_results(slack_results()),
        ];
    actions.extend(read::read_action_metadata());
    for action in &mut actions {
        action.authentication = Some(ActionAuthenticationMetadata::required(vec![
            ActionAuthenticationAlternative::secrets(["token"]),
        ]));
    }

    ProviderMetadata {
        name: "slack".into(),
        actions,
        metadata: ProviderRuntimeMetadata {
            credential_scopes: vec!["slack".into()],
            contract: None,
            execution_profile: Default::default(),
        },
    }
}

pub fn token_param() -> ParameterMetadata {
    ParameterMetadata::required("token", RuninatorType::String)
        .secret()
        .inject(CredentialInjection::Parameter {
            name: "token".into(),
            template: "${secret}".into(),
        })
        .inject(CredentialInjection::Header {
            name: "Authorization".into(),
            template: "Bearer ${secret}".into(),
        })
}

pub fn attachment_type() -> RuninatorType {
    RuninatorType::open_typed_structure(
        [
            ("fallback", RuninatorField::optional(RuninatorType::String)),
            ("color", RuninatorField::optional(RuninatorType::String)),
            ("pretext", RuninatorField::optional(RuninatorType::String)),
            (
                "author_name",
                RuninatorField::optional(RuninatorType::String),
            ),
            (
                "author_link",
                RuninatorField::optional(RuninatorType::String),
            ),
            (
                "author_icon",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("title", RuninatorField::optional(RuninatorType::String)),
            (
                "title_link",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("text", RuninatorField::optional(RuninatorType::String)),
            (
                "fields",
                RuninatorField::optional(RuninatorType::array(attachment_field_type())),
            ),
            ("image_url", RuninatorField::optional(RuninatorType::String)),
            ("thumb_url", RuninatorField::optional(RuninatorType::String)),
            ("footer", RuninatorField::optional(RuninatorType::String)),
            (
                "footer_icon",
                RuninatorField::optional(RuninatorType::String),
            ),
            ("ts", RuninatorField::optional(RuninatorType::Integer)),
            (
                "mrkdwn_in",
                RuninatorField::optional(RuninatorType::array(RuninatorType::String)),
            ),
        ],
        RuninatorType::Any,
    )
}

pub fn slack_results() -> Vec<ResultMetadata> {
    vec![
        ResultMetadata::new("ok", RuninatorType::Boolean),
        ResultMetadata::new("channel", RuninatorType::String),
        ResultMetadata::new("ts", RuninatorType::String),
        ResultMetadata::new("message", RuninatorType::map(RuninatorType::Any)),
    ]
}

pub fn attachment_field_type() -> RuninatorType {
    RuninatorType::open_typed_structure(
        [
            ("title", RuninatorField::optional(RuninatorType::String)),
            ("value", RuninatorField::optional(RuninatorType::String)),
            ("short", RuninatorField::optional(RuninatorType::Boolean)),
        ],
        RuninatorType::Any,
    )
}

pub mod read;
