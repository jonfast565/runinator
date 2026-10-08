use lettre::{
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
    message::{Mailbox, header::ContentType},
    transport::smtp::authentication::Credentials,
};
use runinator_models::json;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_models::runs::TaskExecutionResult;
use runinator_models::value::Value;
use runinator_platform::env;
use runinator_platform::errors::SendableError;

use crate::errors::{
    INVALID, INVALID_PARAMS, NOTIFICATION_INVALID_PARAMS, NOTIFICATION_POST, NOTIFICATION_RESPONSE,
    NOTIFICATION_SERVICE_URL, SMTP_CONFIG, SMTP_SEND,
};
use crate::params::{EmailSendParams, NotificationPayload, NotificationSendParams};

pub(crate) async fn send_email(
    request: &ProviderExecutionRequest,
) -> Result<TaskExecutionResult, SendableError> {
    let params: EmailSendParams = serde_json::from_value(request.parameters.clone().into())
        .map_err(|err| INVALID_PARAMS.error(err))?;
    if params.to.trim().is_empty() {
        return Err(invalid("missing recipient"));
    }
    if params.subject.trim().is_empty() {
        return Err(invalid("missing subject"));
    }

    let host = params
        .smtp_host
        .or_else(|| env::string("SMTP_HOST"))
        .ok_or_else(|| invalid("missing smtp_host (provide via parameters or SMTP_HOST env)"))?;
    let port = params
        .smtp_port
        .or_else(|| env::parse("SMTP_PORT"))
        .unwrap_or(587u16);
    let user = params
        .smtp_user
        .or_else(|| env::string("SMTP_USER"))
        .unwrap_or_default();
    let password = params
        .smtp_password
        .or_else(|| env::string("SMTP_PASSWORD"))
        .unwrap_or_default();
    let from = params
        .from
        .or_else(|| env::string("SMTP_FROM"))
        .unwrap_or_else(|| user.clone());

    if from.trim().is_empty() {
        return Err(invalid(
            "missing from address (provide via parameters or SMTP_FROM env)",
        ));
    }

    let from_mailbox: Mailbox = from.parse().map_err(|err: lettre::address::AddressError| {
        invalid(&format!("invalid from address: {err}"))
    })?;
    let to_mailbox: Mailbox = params
        .to
        .parse()
        .map_err(|err: lettre::address::AddressError| {
            invalid(&format!("invalid to address: {err}"))
        })?;

    let body_text = params.body.unwrap_or_default();
    let email = build_email(
        from_mailbox,
        to_mailbox,
        &params.subject,
        &body_text,
        params.html_body,
    )?;

    let transport_builder = AsyncSmtpTransport::<Tokio1Executor>::relay(&host)
        .map_err(|err| SMTP_CONFIG.error(err))?
        .port(port);
    let mailer = if !user.is_empty() {
        transport_builder
            .credentials(Credentials::new(user, password))
            .build()
    } else {
        transport_builder.build()
    };

    mailer
        .send(email)
        .await
        .map_err(|err| SMTP_SEND.error(err))?;

    let notification_id = post_notification(NotificationPayload {
        workflow_run_id: request.run_id,
        channel: "email".into(),
        severity: "info".into(),
        title: format!("Email: {}", params.subject),
        body: Some(body_text),
        target: Some(params.to.clone()),
        metadata: json!({ "subject": params.subject, "from": from }),
    })
    .await
    .ok();

    let output = json!({
        "sent": true,
        "notification_id": notification_id,
        "recipient": params.to
    });

    Ok(TaskExecutionResult {
        message: Some(format!("Email sent to {}", params.to)),
        output_json: Some(output),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

pub(crate) async fn send_notification(
    request: &ProviderExecutionRequest,
) -> Result<TaskExecutionResult, SendableError> {
    let params: NotificationSendParams = serde_json::from_value(request.parameters.clone().into())
        .map_err(|err| NOTIFICATION_INVALID_PARAMS.error(err))?;
    if params.title.trim().is_empty() {
        return Err(invalid("missing title"));
    }
    let notification_id = post_notification(NotificationPayload {
        workflow_run_id: request.run_id,
        channel: "in_app".into(),
        severity: params.severity.unwrap_or_else(|| "info".into()),
        title: params.title.clone(),
        body: params.body,
        target: params.target,
        metadata: params.metadata,
    })
    .await?;

    let output = json!({
        "notification_id": notification_id,
        "title": params.title,
    });

    Ok(TaskExecutionResult {
        message: Some(format!("Notification posted: {}", params.title)),
        output_json: Some(output),
        chunks: Vec::new(),
        artifacts: Vec::new(),
    })
}

async fn post_notification(payload: NotificationPayload) -> Result<String, SendableError> {
    let service_url = env::string("RUNINATOR_SERVICE_URL")
        .ok_or_else(|| NOTIFICATION_SERVICE_URL.error("missing RUNINATOR_SERVICE_URL"))?;
    if service_url.trim().is_empty() {
        return Err(NOTIFICATION_SERVICE_URL.error("empty RUNINATOR_SERVICE_URL"));
    }
    let url = format!("{}/notifications", service_url.trim_end_matches('/'));
    let body = json!({
        "workflow_run_id": payload.workflow_run_id,
        "channel": payload.channel,
        "severity": payload.severity,
        "title": payload.title,
        "body": payload.body,
        "target": payload.target,
        "metadata": payload.metadata,
    });
    // Bound the notification request so a stalled service URL cannot hang the action indefinitely.
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|err| NOTIFICATION_POST.error(err))?;
    let response = client
        .post(url)
        .json(&body)
        .send()
        .await
        .map_err(|err| NOTIFICATION_POST.error(err))?;
    let status = response.status();
    if !status.is_success() {
        return Err(NOTIFICATION_POST.error(format!("notification service returned {status}")));
    }
    let json: Value = response
        .json()
        .await
        .map_err(|err| NOTIFICATION_RESPONSE.error(err))?;
    json.get("id")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| NOTIFICATION_RESPONSE.error("missing notification id"))
}

fn build_email(
    from: Mailbox,
    to: Mailbox,
    subject: &str,
    body_text: &str,
    html_body: Option<String>,
) -> Result<Message, SendableError> {
    let builder = Message::builder().from(from).to(to).subject(subject);
    let email = match html_body {
        Some(html) => builder.header(ContentType::TEXT_HTML).body(html),
        None => builder
            .header(ContentType::TEXT_PLAIN)
            .body(body_text.to_owned()),
    };
    email.map_err(|err| invalid(&format!("failed to build email: {err}")))
}

#[cfg(test)]
#[path = "send_tests.rs"]
mod send_tests;

fn invalid(message: &str) -> SendableError {
    INVALID.error(message)
}
