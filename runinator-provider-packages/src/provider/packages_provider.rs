#[allow(unused_imports)]
use super::*;

pub struct PackagesProvider {
    pub(super) runtime: Arc<dyn InvocationRuntime>,
}

impl Default for PackagesProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PackagesProvider {
    pub fn new() -> Self {
        Self {
            runtime: Arc::new(runinator_package_runtime::PackageInvocationRuntime),
        }
    }

    /// build one over a specific runtime, which is how a kubernetes-job backend will slot in.
    pub fn with_runtime(runtime: Arc<dyn InvocationRuntime>) -> Self {
        Self { runtime }
    }
}

impl Provider for PackagesProvider {
    fn name(&self) -> String {
        PACKAGES_PROVIDER.to_string()
    }

    fn metadata(&self) -> ProviderMetadata {
        runinator_provider_metadata::packages::metadata()
    }

    fn execute_service(
        &self,
        request: ProviderExecutionRequest,
        sink: Option<Arc<dyn ProviderEventSink>>,
        token: CancellationToken,
    ) -> Result<TaskExecutionResult, SendableError> {
        if request.action_function != PACKAGES_INVOKE {
            return Err(INVALID_REQUEST.error(format!(
                "unknown function '{}'; the packages provider offers only '{PACKAGES_INVOKE}'",
                request.action_function
            )));
        }
        let mut invocation = InvocationRequest::parse(&request)?;
        let mut host_request = request.clone();
        host_request.parameters = invocation.input.clone();
        if let Some(provider) = request
            .parameters
            .get(runinator_models::packages::INVOKE_PROVIDER_METADATA)
            .map(|value| value.decode::<ProviderMetadata>())
            .transpose()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?
        {
            host_request.action_name = provider.name;
        }
        if let Some(export) = invocation
            .context
            .get("export")
            .and_then(|export| export.as_str())
        {
            host_request.action_function = export.to_string();
        }
        if !invocation.context.is_object() {
            invocation.context = runinator_models::json!({});
        }
        invocation.context.as_object_mut().unwrap().insert(
            "request".into(),
            serde_json::to_value(&host_request)
                .map(runinator_models::value::Value::from)
                .map_err(|error| INVALID_REQUEST.error(error.to_string()))?,
        );
        let implementation = request
            .parameters
            .get(runinator_models::packages::INVOKE_IMPLEMENTATION)
            .map(|value| value.decode::<runinator_models::packages::PackageExportImplementation>())
            .transpose()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?
            .unwrap_or_default();
        let inline = if implementation
            == runinator_models::packages::PackageExportImplementation::InlineCode
        {
            Some(runinator_package_runtime::InlineInvocation::normalize(
                invocation.clone(),
                &token,
            )?)
        } else {
            None
        };
        if let Some(inline) = &inline {
            invocation = inline.request.clone();
        }
        let requested_execution = invocation.runtime.execution;
        invocation = invocation.with_effective_execution();
        if let Some(sink) = &sink {
            sink.emit(ProviderExecutionEvent::Progress {
                kind: "package.execution".into(),
                payload: runinator_models::json!({
                    "requested": requested_execution,
                    "effective": invocation.runtime.execution,
                    "backend": if invocation.runtime.execution == runinator_models::packages::PackageExecutionMode::Host { "host" } else { self.runtime.name() },
                    "policy": invocation.execution_policy,
                    "reason": if invocation.execution_policy == runinator_models::packages::PackageExecutionPolicy::ContainerOnly { "active profile requires container execution" } else { "active profile permits the requested execution mode" },
                }),
            });
        }
        let readiness = if invocation.runtime.execution
            == runinator_models::packages::PackageExecutionMode::Host
        {
            Ok(())
        } else {
            self.runtime.readiness()
        };
        runinator_package_runtime::observe_executor(
            if invocation.runtime.execution
                == runinator_models::packages::PackageExecutionMode::Host
            {
                "host"
            } else {
                self.runtime.name()
            },
            &readiness,
        );
        readiness?;
        // logs stream while the container runs rather than being replayed after it, so a long
        // invocation is observable instead of silent until it ends.
        let failure = Arc::new(std::sync::Mutex::new(None));
        let logs = Some(Arc::new(EventSink {
            sink: sink.clone(),

            cancellation: token.clone(),

            failure: failure.clone(),
        }) as Arc<dyn LineSink>);
        let _controls = if request.events_jsonl_path.is_empty() {
            None
        } else {
            Some(InvocationControlGuard::start(
                &request.events_jsonl_path,
                sink.as_ref().and_then(|sink| sink.take_terminal_control()),
                token.clone(),
                failure.clone(),
            )?)
        };
        let outcome = self.runtime.invoke(&invocation, logs, token);
        if let Some(error) = failure
            .lock()
            .map_err(|error| INVALID_REQUEST.error(error.to_string()))?
            .take()
        {
            return Err(error);
        }
        let outcome = outcome?;
        if let Some(inline) = &inline {
            inline.validate_output(&outcome.output)?;
        }

        let mut message = format!(
            "{} completed in {:.2}s",
            invocation.handler,
            outcome.duration.as_secs_f64()
        );
        if outcome.truncated {
            // said explicitly rather than presenting a partial log as the whole of one.
            message.push_str(" (output truncated)");
        }
        Ok(TaskExecutionResult {
            message: Some(message),
            output_json: Some(outcome.output),
            chunks: Vec::new(),
            artifacts: Vec::new(),
        })
    }
}
