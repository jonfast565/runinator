mod protocol_sink;

use runinator_models::runs::{
    ProviderExecutionEvent, ProviderExecutionRequest, ProviderTerminalControl,
};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use runinator_plugin::provider::{Provider, ProviderEventSink};
use std::{
    io::BufReader,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};

fn main() {
    if let Err(error) = invoke() {
        let reported = error.downcast_ref::<runinator_platform::errors::RuntimeError>();
        let message = reported
            .map(|error| error.message().to_string())
            .unwrap_or_else(|| error.to_string());
        let report = runinator_models::json!({"protocol":1,"kind":"error","code":runinator_platform::errors::extract_error_code(error.as_ref()).unwrap_or_else(|| "FUNC004".into()),"key":reported.map(|error| error.key()).unwrap_or("packages.reported_error"),"message":message.chars().take(8192).collect::<String>()});
        if let Ok(output) = std::env::var("RUNINATOR_OUTPUT")
            && let Some(parent) = std::path::Path::new(&output).parent()
        {
            let temporary = parent.join("error.json.partial");
            if serde_json::to_vec(&report)
                .ok()
                .is_some_and(|bytes| std::fs::write(&temporary, bytes).is_ok())
            {
                let _ = std::fs::rename(temporary, parent.join("error.json"));
            }
        }
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn invoke() -> Result<(), SendableError> {
    let input = std::env::var("RUNINATOR_INPUT")?;
    let payload: runinator_models::value::Value =
        serde_json::from_slice(&runinator_platform::filesystem::read_file_limited(
            std::path::Path::new(&input),
            16 * 1024 * 1024,
        )?)?;
    let mut request = payload
        .get("context")
        .and_then(|context| context.get("request"))
        .ok_or_else(|| std::io::Error::other("invocation context is missing"))?
        .decode::<ProviderExecutionRequest>()?;
    let handler = std::env::var("RUNINATOR_HANDLER")?;
    let (name, function) = handler
        .rsplit_once('.')
        .ok_or_else(|| std::io::Error::other("handler must name provider.action"))?;
    request.action_name = name.to_string();
    request.action_function = function.to_string();
    request.parameters = payload.get("input").cloned().unwrap_or_default();
    let provider: Box<dyn Provider> = match name {
        "ai-command" => Box::new(runinator_provider_ai::AiCommandProvider),
        "console" => Box::new(runinator_provider_console::ConsoleProvider {}),
        "local" => Box::new(runinator_provider_local_files::LocalProvider),
        "workspace" => Box::new(runinator_provider_workspace::WorkspaceProvider),
        "std" => Box::new(runinator_provider_std::StdProvider),
        _ => return Err(std::io::Error::other("unknown native package").into()),
    };
    let (sender, receiver) = mpsc::channel::<ProviderTerminalControl>();
    let sink = Arc::new(protocol_sink::ProtocolSink {
        controls: Mutex::new(Some(receiver)),
    });
    let token = CancellationToken::new();
    let done = Arc::new(AtomicBool::new(false));
    let parent = std::path::Path::new(&request.events_jsonl_path)
        .parent()
        .ok_or_else(|| std::io::Error::other("effect work directory is missing"))?
        .to_path_buf();
    let reader_done = done.clone();
    let reader_token = token.clone();
    let controls = std::thread::spawn(move || {
        let mut position = 0;
        while !reader_done.load(Ordering::Acquire) {
            if parent.join("cancel.signal").exists() {
                reader_token.cancel();
            }
            if let Ok(mut file) = std::fs::File::open(parent.join("package-controls.jsonl")) {
                use std::io::{Seek, SeekFrom};
                let _ = file.seek(SeekFrom::Start(position));
                let mut reader = BufReader::new(file);
                loop {
                    match runinator_platform::bounded_line::BoundedLine::read(
                        &mut reader,
                        64 * 1024,
                    ) {
                        Ok(Some(line)) if !line.truncated => {
                            position += line.bytes.len() as u64 + 1;
                            match serde_json::from_slice(&line.bytes) {
                                Ok(control) => {
                                    let _ = sender.send(control);
                                }
                                Err(_) => {
                                    reader_token.cancel();
                                    return Err(std::io::Error::other(
                                        "invalid terminal control protocol frame",
                                    ));
                                }
                            }
                        }
                        Ok(None) => break,
                        _ => {
                            reader_token.cancel();
                            return Err(std::io::Error::other(
                                "terminal control frame exceeds its byte budget",
                            ));
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    });
    let result = provider.execute_service(request, Some(sink.clone()), token);
    done.store(true, Ordering::Release);
    controls
        .join()
        .map_err(|_| std::io::Error::other("terminal controls reader failed"))??;
    let result = result?;
    if let Some(message) = result.message {
        sink.emit(ProviderExecutionEvent::Message { message });
    }
    for chunk in result.chunks {
        sink.emit(ProviderExecutionEvent::Chunk {
            stream: chunk.stream,
            content: chunk.content,
        });
    }
    for artifact in result.artifacts {
        sink.emit(ProviderExecutionEvent::Artifact {
            name: artifact.name,
            mime_type: artifact.mime_type,
            size_bytes: artifact.size_bytes,
            uri: artifact.uri,
            metadata: artifact.metadata,
        });
    }
    let output = std::env::var("RUNINATOR_OUTPUT")?;
    std::fs::write(
        output,
        serde_json::to_vec(&result.output_json.unwrap_or_default())?,
    )?;
    Ok(())
}
