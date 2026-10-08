use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use aws_config::BehaviorVersion;
use aws_config::meta::region::RegionProviderChain;
use aws_credential_types::Credentials;
use aws_sdk_dynamodb::Client;
use aws_sdk_dynamodb::config::Region;
use aws_sdk_dynamodb::types::AttributeValue;
use log::info;
use runinator_models::runs::EffectArtifact;
use runinator_models::runs::ProviderExecutionRequest;
use runinator_platform::errors::SendableError;
use runinator_provider_support::sanitize_file_stem;

use crate::errors::{DYNAMO_TIMEOUT, MISSING_KEY_CONDITION, MISSING_PARTIQL_STATEMENT};
use runinator_data_export::data_export::{
    TableData, TableExportContext, TableExporter, csv::CsvTableExporter, excel::ExcelTableExporter,
};
use serde::Deserialize;
use serde_json::{Value as JsonValue, json};
use tokio::time;

pub fn run_dynamo_dump(
    execution: ProviderExecutionRequest,
) -> Result<DynamoDumpResult, SendableError> {
    let mut request: DynamoDumpRequest =
        serde_json::from_value(execution.parameters.into()).map_err(to_sendable)?;
    let timeout = normalize_timeout(execution.timeout_secs);
    let credentials = execution
        .execution_profile
        .as_ref()
        .map(export_profile_credentials)
        .transpose()?;
    if request.region.is_none() {
        request.region = execution
            .execution_profile
            .as_ref()
            .and_then(|profile| {
                profile
                    .environment
                    .get("AWS_REGION")
                    .or_else(|| profile.environment.get("AWS_DEFAULT_REGION"))
            })
            .cloned();
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .thread_name("runinator-aws")
        .build()
        .map_err(to_sendable)?;

    runtime.block_on(async move { execute_dump(request, timeout, credentials).await })
}

fn export_profile_credentials(
    profile: &runinator_models::execution_profiles::MaterializedExecutionProfile,
) -> Result<Credentials, SendableError> {
    let mut command = std::process::Command::new("aws");
    command.args(["configure", "export-credentials", "--format", "process"]);
    if let Some(home) = &profile.home {
        command.env("HOME", home);
    }
    command.envs(&profile.environment);
    let output = command.output().map_err(to_sendable)?;
    if !output.status.success() {
        return Err(to_sendable(std::io::Error::other(format!(
            "AWS credential export failed with {}",
            output.status
        ))));
    }
    let value: ExportedCredentials = serde_json::from_slice(&output.stdout).map_err(to_sendable)?;
    Ok(Credentials::new(
        value.access_key_id,
        value.secret_access_key,
        value.session_token,
        None,
        "runinator-execution-profile",
    ))
}

async fn execute_dump(
    request: DynamoDumpRequest,
    timeout: Duration,
    credentials: Option<Credentials>,
) -> Result<DynamoDumpResult, SendableError> {
    let timeout_secs = timeout.as_secs();
    let fut = async {
        let client = build_client(&request, credentials).await?;
        let items = match request.query_type {
            DynamoQueryType::Query => query_items(&client, &request).await?,
            DynamoQueryType::Partiql => execute_partiql(&client, &request).await?,
        };
        info!(
            "Fetched {} item(s) from DynamoDB table {}",
            items.len(),
            request.table_name
        );

        let table = items_to_table_data(&items);
        export_results(&request, table)
    };

    match time::timeout(timeout, fut).await {
        Ok(result) => result,
        Err(_) => Err(DYNAMO_TIMEOUT.error(format!(
            "Timed out after {} second(s) while querying DynamoDB table {}",
            timeout_secs, request.table_name
        ))),
    }
}

async fn build_client(
    request: &DynamoDumpRequest,
    credentials: Option<Credentials>,
) -> Result<Client, SendableError> {
    let explicit_region = request
        .region
        .as_ref()
        .map(|name| Region::new(name.to_string()));

    let region_provider = RegionProviderChain::first_try(explicit_region)
        .or_default_provider()
        .or_else("us-east-1");

    let mut loader = aws_config::defaults(BehaviorVersion::v2026_01_12()).region(region_provider);
    if let Some(credentials) = credentials {
        loader = loader.credentials_provider(credentials);
    }
    let shared_config = loader.load().await;

    Ok(Client::new(&shared_config))
}

async fn query_items(
    client: &Client,
    request: &DynamoDumpRequest,
) -> Result<Vec<HashMap<String, AttributeValue>>, SendableError> {
    let key_condition = request.key_condition_expression.as_ref().ok_or_else(|| {
        MISSING_KEY_CONDITION
            .error("key_condition_expression is required when query_type is 'query'")
    })?;
    let key_condition_expr = key_condition.as_str();

    let expression_values =
        convert_expression_attribute_values(&request.expression_attribute_values)?;
    let expression_names = if request.expression_attribute_names.is_empty() {
        None
    } else {
        Some(request.expression_attribute_names.clone())
    };

    let mut items = Vec::new();
    let mut exclusive_start_key: Option<HashMap<String, AttributeValue>> = None;

    loop {
        let mut builder = client.query();
        builder = builder.table_name(&request.table_name);
        builder = builder.key_condition_expression(key_condition_expr);

        if let Some(index_name) = &request.index_name {
            builder = builder.index_name(index_name);
        }
        if let Some(filter) = &request.filter_expression {
            builder = builder.filter_expression(filter);
        }
        if let Some(projection) = &request.projection_expression {
            builder = builder.projection_expression(projection);
        }
        if let Some(ref names) = expression_names {
            builder = builder.set_expression_attribute_names(Some(names.clone()));
        }
        if let Some(ref values) = expression_values {
            builder = builder.set_expression_attribute_values(Some(values.clone()));
        }
        if let Some(limit) = sanitize_limit(request.limit) {
            builder = builder.limit(limit);
        }
        if let Some(flag) = request.consistent_read {
            builder = builder.consistent_read(flag);
        }
        if let Some(flag) = request.scan_index_forward {
            builder = builder.scan_index_forward(flag);
        }
        if let Some(ref start_key) = exclusive_start_key {
            builder = builder.set_exclusive_start_key(Some(start_key.clone()));
        }

        let response = builder.send().await.map_err(to_sendable)?;

        if let Some(page_items) = response.items {
            items.extend(page_items);
        }

        let Some(last_key) = response.last_evaluated_key else {
            break;
        };
        exclusive_start_key = Some(last_key);
    }

    Ok(items)
}

async fn execute_partiql(
    client: &Client,
    request: &DynamoDumpRequest,
) -> Result<Vec<HashMap<String, AttributeValue>>, SendableError> {
    let statement = request.partiql_statement.as_ref().ok_or_else(|| {
        MISSING_PARTIQL_STATEMENT
            .error("partiql_statement is required when query_type is 'partiql'")
    })?;
    let statement_text = statement.as_str();

    let parameters = convert_partiql_parameters(request.partiql_parameters.as_deref())?;

    let mut items = Vec::new();
    let mut next_token: Option<String> = None;

    loop {
        let mut builder = client.execute_statement().statement(statement_text);
        if let Some(ref params) = parameters {
            builder = builder.set_parameters(Some(params.clone()));
        }
        if let Some(token) = &next_token {
            builder = builder.set_next_token(Some(token.clone()));
        }
        if let Some(limit) = sanitize_limit(request.limit) {
            builder = builder.limit(limit);
        }
        if let Some(flag) = request.consistent_read {
            builder = builder.consistent_read(flag);
        }

        let response = builder.send().await.map_err(to_sendable)?;

        if let Some(page_items) = response.items {
            items.extend(page_items);
        }

        let Some(token) = response.next_token else {
            break;
        };
        next_token = Some(token);
    }

    Ok(items)
}

fn export_results(
    request: &DynamoDumpRequest,
    table: TableData,
) -> Result<DynamoDumpResult, SendableError> {
    let dump_dir = PathBuf::from(&request.dump_folder);
    fs::create_dir_all(&dump_dir).map_err(to_sendable)?;

    let file_stem = request
        .file_name
        .as_deref()
        .map(sanitize_file_stem)
        .filter(|stem| !stem.is_empty())
        .unwrap_or_else(|| sanitize_file_stem(&request.table_name));

    let output_path = dump_dir.join(format!("{}.{}", file_stem, request.format.file_extension()));

    let exporter: Box<dyn TableExporter> = match request.format {
        DumpFormat::Excel => Box::new(ExcelTableExporter::new()),
        DumpFormat::Csv => Box::new(CsvTableExporter::new()),
    };

    let mut sheet_name_holder: Option<String> = None;
    if request.format.requires_sheet_name() {
        sheet_name_holder = Some(
            request
                .sheet_name
                .clone()
                .unwrap_or_else(|| request.table_name.clone()),
        );
    }

    let context = TableExportContext {
        sheet_name: sheet_name_holder.as_deref(),
    };

    let rows = table.rows.len();
    exporter.export(&output_path, &table, &context)?;
    let size_bytes = fs::metadata(&output_path).map_err(to_sendable)?.len() as i64;
    info!("Exported {} row(s) to {}", rows, output_path.display());

    let artifact = EffectArtifact {
        name: output_path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| request.table_name.clone()),
        mime_type: request.format.mime_type().to_string(),
        size_bytes,
        uri: output_path.to_string_lossy().into_owned(),
        metadata: json!({
            "provider": "AWS",
            "service": "DynamoDB",
            "table_name": request.table_name,
            "query_type": request.query_type.as_str(),
            "rows": rows,
            "format": request.format.as_str(),
        })
        .into(),
    };

    Ok(DynamoDumpResult { rows, artifact })
}

fn sanitize_limit(limit: Option<i32>) -> Option<i32> {
    limit.filter(|value| *value > 0)
}

fn normalize_timeout(timeout_secs: i64) -> Duration {
    if timeout_secs <= 0 {
        return Duration::from_secs(60);
    }
    Duration::from_secs(timeout_secs as u64)
}

fn to_sendable<E>(err: E) -> SendableError
where
    E: Error + Send + Sync + 'static,
{
    Box::new(err)
}

mod dump_format;
use self::dump_format::DumpFormat;

mod dynamo_query_type;
use self::dynamo_query_type::DynamoQueryType;

mod exported_credentials;
use exported_credentials::ExportedCredentials;

mod dynamo_dump_result;
pub use dynamo_dump_result::DynamoDumpResult;

mod dynamo_dump_request;
use dynamo_dump_request::DynamoDumpRequest;

mod attribute_values;
use attribute_values::{
    convert_expression_attribute_values, convert_partiql_parameters, items_to_table_data,
};
