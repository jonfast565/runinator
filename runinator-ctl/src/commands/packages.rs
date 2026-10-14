use super::*;

use runinator_models::packages::{CodePackage, PackageCatalogEntry, PackageDetail};
use runinator_pack::packages::PackageSource;

use runinator_ctl_core::cli::PackageCommands;

pub(super) async fn packages(
    client: &Client,
    command: &PackageCommands,
    json_output: bool,
) -> Result<()> {
    match command {
        // validate is intercepted before dispatch (it is offline); reaching here means that wiring
        // changed, so report it rather than silently contacting the web service.
        PackageCommands::Init { .. }
        | PackageCommands::Validate { .. }
        | PackageCommands::Describe { .. }
        | PackageCommands::Prepare { .. }
        | PackageCommands::Test { .. } => packages_local(command, json_output),
        PackageCommands::Invoke {
            target,
            alias,
            version,
            input,
            input_file,
        } => {
            let (package, export) = target
                .rsplit_once('.')
                .ok_or_else(|| err("the function target must be package.export"))?;
            let input = match (input, input_file) {
                (Some(_), Some(_)) => return Err(err("pass --input or --input-file, not both")),
                (Some(text), None) => serde_json::from_str::<Value>(text)
                    .map_err(|e| err(format!("--input must be valid json: {e}")))?,
                (None, Some(path)) => params::load_json_file(path)?,
                (None, None) => Value::Object(Map::new()),
            };
            let result = client
                .invoke_package(package, export, alias.as_deref(), *version, &input)
                .await?;
            if json_output {
                return output::json(&result);
            }
            println!("{}", serde_json::to_string_pretty(&result)?);
            Ok(())
        }
        PackageCommands::List => {
            let packages = client.fetch_packages().await?;
            if json_output {
                return output::json(&packages);
            }
            print_packages(&packages);
            Ok(())
        }
        PackageCommands::Show { package } => {
            let detail = client.fetch_package(package).await?;
            if json_output {
                return output::json(&detail);
            }
            print_package(&detail);
            Ok(())
        }
        PackageCommands::Catalog => {
            let entries = client.fetch_package_catalog().await?;
            if json_output {
                return output::json(&entries);
            }
            print_catalog(&entries);
            Ok(())
        }
        PackageCommands::Publish { path, alias } => {
            publish(client, path, alias.as_deref(), json_output).await
        }
        PackageCommands::Versions { package } => {
            let detail = client.fetch_package(package).await?;
            if json_output {
                return output::json(&detail.versions);
            }
            print_versions(&detail);
            Ok(())
        }
        PackageCommands::Alias {
            package,
            alias,
            version,
            from,
        } => {
            let moved = client
                .set_package_alias(package, alias, *version, from.as_deref())
                .await?;
            if json_output {
                return output::json(&moved);
            }
            println!("{} -> version {}", moved.name, moved.version);
            Ok(())
        }
        PackageCommands::Unalias { package, alias } => {
            let result = client.delete_package_alias(package, alias).await?;
            if json_output {
                return output::json(&result);
            }
            println!("deleted alias {alias}");
            Ok(())
        }
        PackageCommands::Delete { package } => {
            let result = client.delete_package(package).await?;
            if json_output {
                return output::json(&result);
            }
            println!("archived package {package}");
            Ok(())
        }
        PackageCommands::Restore { package } => {
            let result = client.restore_package(package).await?;
            if json_output {
                return output::json(&result);
            }
            println!("restored package {package}");
            Ok(())
        }
    }
}

/// compile and check a package without contacting the web service.
///
/// offline so a package can be checked in a pre-commit hook or a build with no server reachable,
/// and so the digest a publish would upload can be seen before publishing anything.
pub fn packages_validate(path: &Path, json_output: bool) -> Result<()> {
    let source = PackageSource::load(path).map_err(|error| err(error.to_string()))?;
    if json_output {
        return output::json(&json!({
            "package": source.qualified_name(),
            "digest": source.archive.digest,
            "size_bytes": source.archive.size_bytes(),
            "files": source.archive.files,
            "exports": source
                .manifest
                .sorted_exports()
                .iter()
                .map(|export| export.name.clone())
                .collect::<Vec<_>>(),
        }));
    }
    println!("package: {}", source.qualified_name());
    println!("runtime: {}", source.manifest.runtime.runtime);
    println!("digest:  {}", source.archive.digest);
    println!(
        "archive: {} files, {} bytes",
        source.archive.files.len(),
        source.archive.size_bytes()
    );
    println!();
    println!("{:<24} handler", "export");
    for export in source.manifest.sorted_exports() {
        println!(
            "{:<24} {}",
            runinator_platform::strings::truncate(&export.name, 24),
            export.handler
        );
    }
    Ok(())
}

/// Local package authoring uses the same preparation cache and provider protocol as a worker.
pub fn packages_local(command: &PackageCommands, json_output: bool) -> Result<()> {
    use runinator_package_runtime::{InvocationRequest, prepare_package};
    use runinator_platform::cancellation_token::CancellationToken;
    use runinator_plugin::provider::Provider;
    let path = match command {
        PackageCommands::Init {
            path,
            language,
            name,
            namespace,
        } => {
            let files = runinator_package_sdk::scaffold(language, name, namespace).map_err(err)?;
            if path.exists() {
                return Err(err("package destination already exists"));
            }
            fs::create_dir_all(path)?;
            for (name, bytes) in files {
                let target = path.join(name);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::write(target, bytes)?;
            }
            return output::json(
                &json!({"directory": path.to_string_lossy(), "language": language, "sdk_version": runinator_package_sdk::SDK_VERSION}),
            );
        }
        PackageCommands::Validate { path } => return packages_validate(path, json_output),
        PackageCommands::Describe { path, write } => {
            let source = PackageSource::load(path).map_err(|error| err(error.to_string()))?;
            if source.manifest.runtime.sdk.is_some() {
                let manifest = sdk_manifest(path, &source.manifest)?;
                if *write {
                    fs::write(
                        path.join(runinator_pack::packages::MANIFEST_FILE),
                        format!("{manifest}\n"),
                    )?;
                }
                return output::json(&manifest);
            }
            if *write {
                return Err(err("--write requires a versioned SDK package"));
            }
            if source.manifest.runtime.execution
                == runinator_models::packages::PackageExecutionMode::Host
                && source.manifest.runtime.runtime.starts_with("py")
            {
                let export = &source.manifest.exports[0];
                let module = export
                    .handler
                    .rsplit_once('.')
                    .ok_or_else(|| err("Python handlers require module.function"))?
                    .0
                    .to_owned();
                let invocation = InvocationRequest {
                    execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
                    package_path: path.canonicalize()?,
                    handler: export.handler.clone(),
                    runtime: source.manifest.runtime.clone(),
                    limits: export.limits.clone(),
                    input: json!({}),
                    context: json!({}),
                    timeout_secs: export.limits.timeout_seconds,
                };
                let mut described = runinator_package_runtime::describe_package(
                    &runinator_package_runtime::PackageDescribeRequest {
                        invocation,
                        module,
                        name: source.manifest.name.clone(),
                        namespace: source
                            .manifest
                            .namespace
                            .clone()
                            .ok_or_else(|| err("package namespace is required"))?,
                        provider: source
                            .manifest
                            .provider
                            .as_ref()
                            .map(|provider| provider.name.clone()),
                    },
                    None,
                    CancellationToken::new(),
                )?;
                if let Some(provider) = &source.manifest.provider
                    && let Some(metadata) =
                        described.get_mut("provider").and_then(Value::as_object_mut)
                {
                    metadata.insert("metadata".into(), Value::encode(&provider.metadata)?);
                }
                if let Some(object) = described.as_object_mut() {
                    object.insert("alias".into(), Value::encode(&source.manifest.alias)?);
                    object.insert("exclude".into(), Value::encode(&source.manifest.exclude)?);
                    if let Some(description) = &source.manifest.description {
                        object.insert("description".into(), description.clone().into());
                    }
                }
                return output::json(&described);
            }
            return output::json(&source.manifest.as_value());
        }
        PackageCommands::Prepare { path } | PackageCommands::Test { path, .. } => path,
        _ => return Err(err("this package command requires the control plane")),
    };
    let path = path.canonicalize()?;
    let source = PackageSource::load(&path).map_err(|error| err(error.to_string()))?;
    let export_name = match command {
        PackageCommands::Test { export, .. } => export.as_str(),
        _ => source.manifest.exports[0].name.as_str(),
    };
    let export = source
        .manifest
        .exports
        .iter()
        .find(|export| export.name == export_name)
        .ok_or_else(|| err(format!("package has no export '{export_name}'")))?;
    let mut invocation = InvocationRequest {
        execution_policy: runinator_models::packages::PackageExecutionPolicy::AllowHost,
        package_path: path,
        handler: export.handler.clone(),
        runtime: source.manifest.runtime.clone(),
        limits: export.limits.clone(),
        input: json!({}),
        context: json!({"export": export.name}),
        timeout_secs: export.limits.timeout_seconds,
    };
    if matches!(command, PackageCommands::Prepare { .. }) {
        invocation.timeout_secs = 900;
        invocation.limits.timeout_seconds = 900;
        let prepared = prepare_package(&invocation, None, CancellationToken::new())?;
        return output::json(&prepared);
    }
    let PackageCommands::Test {
        input,
        input_file,
        expected_file,
        ..
    } = command
    else {
        unreachable!()
    };
    invocation.input = match (input, input_file) {
        (Some(_), Some(_)) => return Err(err("pass --input or --input-file, not both")),
        (Some(text), None) => serde_json::from_str::<Value>(text)?,
        (None, Some(path)) => params::load_json_file(path)?,
        (None, None) => json!({}),
    };
    let metadata = runinator_models::packages::export_action_metadata(
        source.manifest.provider.as_ref(),
        &export.name,
        export.description.as_deref(),
        &export.input,
        &export.output,
    )?;
    metadata
        .parameters_type()
        .validate_value(&invocation.input)
        .map_err(|error| err(error.to_string()))?;
    runinator_models::providers::validate_action_authentication(
        &metadata,
        &invocation.input,
        false,
    )
    .map_err(err)?;
    let work = tempfile::tempdir()?;
    let artifact_dir = work.path().join("artifacts");
    fs::create_dir_all(&artifact_dir)?;
    let mut parameters = json!({"package_path": invocation.package_path.to_string_lossy(), "handler": invocation.handler, "runtime": invocation.runtime, "limits": invocation.limits, "input": invocation.input, "context": invocation.context, "callable_metadata": metadata});
    if let Some(provider) = source.manifest.provider.as_ref() {
        parameters
            .as_object_mut()
            .ok_or_else(|| err("invalid invocation configuration"))?
            .insert("provider_metadata".into(), Value::encode(provider)?);
    }
    let request = runinator_models::runs::ProviderExecutionRequest {
        run_id: None,
        action_name: "packages".into(),
        action_function: "invoke".into(),
        parameters,
        timeout_secs: invocation.timeout_secs,
        artifact_dir: artifact_dir.to_string_lossy().into_owned(),
        events_jsonl_path: work
            .path()
            .join("events.jsonl")
            .to_string_lossy()
            .into_owned(),
        idempotency_key: None,
        workspace_path: None,
        execution_profile: None,
        credential_injections: Default::default(),
    };
    let result = runinator_provider_packages::PackagesProvider::new().execute_service(
        request,
        None,
        CancellationToken::new(),
    )?;
    let output = result.output_json.unwrap_or(Value::Null);
    if !metadata.results.is_empty() {
        metadata
            .results_type()
            .validate_value(&output)
            .map_err(|error| err(error.to_string()))?;
    }
    if let Some(expected_file) = expected_file
        && output != params::load_json_file(expected_file)?
    {
        return Err(err("local package result differs from --expected-file"));
    }
    output::json(&output)
}

// archive the directory, upload the bytes only if the server does not already hold them, then
// publish. the probe is the whole reason the digest is computed client-side: an unchanged package
// republishes without moving its bytes over the wire again.
async fn publish(
    client: &Client,
    path: &Path,
    alias: Option<&str>,
    json_output: bool,
) -> Result<()> {
    let mut source = PackageSource::load(path).map_err(|error| err(error.to_string()))?;
    if source.manifest.runtime.sdk.is_some() {
        let manifest = sdk_manifest(path, &source.manifest)?;
        source = PackageSource::with_manifest(path, manifest.decode()?)
            .map_err(|error| err(error.to_string()))?;
    }
    let digest = source.archive.digest.clone();

    let existing = client.fetch_package_artifact(&digest).await?;
    let uploaded = match existing {
        Some(_) => false,
        None => {
            client
                .upload_package_artifact(&digest, source.archive.bytes.clone())
                .await?;
            true
        }
    };

    let mut request = source.publish_request();
    if let Some(alias) = alias {
        request.alias = Some(alias.to_string());
    }
    let version = client.publish_package_version(&request).await?;

    if json_output {
        return output::json(&json!({
            "package": source.qualified_name(),
            "version": version.version,
            "digest": digest,
            "artifact_uploaded": uploaded,
            "alias": request.alias,
        }));
    }
    println!(
        "published {} version {} ({})",
        source.qualified_name(),
        version.version,
        if uploaded {
            "artifact uploaded"
        } else {
            "artifact already stored"
        }
    );
    if let Some(alias) = &request.alias {
        println!("alias {alias} -> version {}", version.version);
    }
    Ok(())
}

fn print_packages(packages: &[CodePackage]) {
    let rows = packages
        .iter()
        .map(|package| {
            vec![
                runinator_platform::strings::truncate(&package.qualified_name(), 32),
                package
                    .latest_version
                    .map(|version| version.to_string())
                    .unwrap_or_else(|| "-".into()),
                runinator_platform::strings::truncate(
                    package.description.as_deref().unwrap_or("-"),
                    40,
                ),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(&["package", "latest", "description"], &rows)
    );
}

fn print_package(detail: &PackageDetail) {
    let aliases = detail
        .aliases
        .iter()
        .map(|alias| format!("{}->{}", alias.name, alias.version))
        .collect::<Vec<_>>()
        .join(", ");
    print!(
        "{}",
        runinator_platform::formatting::table(
            &["package", "description", "versions", "aliases"],
            &[vec![
                detail.package.qualified_name(),
                detail
                    .package
                    .description
                    .clone()
                    .unwrap_or_else(|| "-".into()),
                detail.versions.len().to_string(),
                if aliases.is_empty() {
                    "-".into()
                } else {
                    aliases
                },
            ]],
        )
    );
    let rows = detail
        .exports
        .iter()
        .map(|export| {
            vec![
                runinator_platform::strings::truncate(&export.name, 24),
                export.handler.clone(),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(&["export", "handler"], &rows)
    );
}

fn print_versions(detail: &PackageDetail) {
    let rows = detail
        .versions
        .iter()
        .map(|version| {
            let aliases = detail
                .aliases
                .iter()
                .filter(|alias| alias.version_id == version.id)
                .map(|alias| alias.name.clone())
                .collect::<Vec<_>>()
                .join(",");
            vec![
                version.version.to_string(),
                runinator_platform::strings::truncate(&version.runtime.runtime, 20),
                runinator_platform::strings::truncate(&version.artifact_digest, 28),
                output::time(Some(version.created_at)),
                aliases,
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(
            &["version", "runtime", "digest", "published", "aliases"],
            &rows
        )
    );
}

fn print_catalog(entries: &[PackageCatalogEntry]) {
    let rows = entries
        .iter()
        .map(|entry| {
            vec![
                runinator_platform::strings::truncate(&entry.binding().call_path(), 40),
                entry.version.to_string(),
                entry.aliases.join(","),
            ]
        })
        .collect::<Vec<_>>();
    print!(
        "{}",
        runinator_platform::formatting::table(&["call", "version", "aliases"], &rows)
    );
}

fn sdk_manifest(
    path: &Path,
    manifest: &runinator_pack::packages::PackageManifest,
) -> Result<Value> {
    let mut sources = std::collections::BTreeMap::new();
    for name in runinator_pack::packages::archive_contents(path, &manifest.exclude)? {
        if name.starts_with(".runinator-sdk/") || name.starts_with("runinator_sdk/") {
            continue;
        }
        let target = path.join(&name);
        if fs::metadata(&target)?.len() > 2 * 1024 * 1024 {
            continue;
        }
        if let Ok(text) = String::from_utf8(fs::read(target)?) {
            sources.insert(name, text);
        }
    }
    runinator_package_runtime::regenerate_package_schema(
        &runinator_models::packages::PackageSchemaRequest {
            manifest: manifest.as_value(),
            sources,
        },
        &runinator_platform::cancellation_token::CancellationToken::new(),
    )
    .map_err(|error| err(error.to_string()))
}
