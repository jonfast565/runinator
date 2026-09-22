#[allow(unused_imports)]
use super::*;

pub(super) struct AcpSession {
    sink: Option<Arc<dyn ProviderEventSink>>,
    controls: Option<mpsc::Receiver<ProviderTerminalControl>>,
    token: CancellationToken,
    started: Instant,
    timeout: Duration,
    events: usize,
    bytes: usize,
    stderr: String,
    result: String,
    usage: Value,
    next_id: i64,
    pending_prompts: VecDeque<String>,
}

impl AcpSession {
    pub(super) fn new(
        sink: Option<Arc<dyn ProviderEventSink>>,
        timeout_secs: i64,
        token: CancellationToken,
    ) -> Self {
        let controls = sink.as_ref().and_then(|sink| sink.take_terminal_control());
        Self {
            sink,
            controls,
            token,
            started: Instant::now(),
            timeout: Duration::from_secs(timeout_secs.max(1) as u64),
            events: 0,
            bytes: 0,
            stderr: String::new(),
            result: String::new(),
            usage: Value::Null,
            next_id: 10,
            pending_prompts: VecDeque::new(),
        }
    }

    pub(super) fn wait_response(
        &mut self,
        child: &mut std::process::Child,
        stdin: &mut ChildStdin,
        receiver: &mpsc::Receiver<Line>,
        id: i64,
    ) -> Result<Value, SendableError> {
        loop {
            let event = self.next_event(child, receiver, None)?;
            if event.get("id").and_then(Value::as_i64) == Some(id) {
                if let Some(error) = event.get("error") {
                    return Err(
                        COPILOT_PROTOCOL.error(format!("Copilot ACP request failed: {error}"))
                    );
                }
                return Ok(event);
            }
            self.handle_event(event, stdin)?;
        }
    }

    pub(super) fn run_prompt(
        &mut self,
        child: &mut std::process::Child,
        stdin: &mut ChildStdin,
        receiver: &mpsc::Receiver<Line>,
        session_id: &str,
        prompt: &str,
    ) -> Result<CompletedPrompt, SendableError> {
        let mut request_id = self.send_prompt(stdin, session_id, prompt)?;
        loop {
            self.drain_controls(stdin, session_id)?;
            let event = self.next_event(child, receiver, Some((stdin, session_id)))?;
            if event.get("id").and_then(Value::as_i64) == Some(request_id) {
                if let Some(error) = event.get("error") {
                    return Err(COPILOT_PROTOCOL.error(format!("Copilot prompt failed: {error}")));
                }
                if let Some(prompt) = self.pending_prompts.pop_front() {
                    self.result.clear();
                    request_id = self.send_prompt(stdin, session_id, &prompt)?;
                    continue;
                }
                let stop_reason = event
                    .pointer("/result/stopReason")
                    .and_then(Value::as_str)
                    .unwrap_or("unknown")
                    .to_owned();
                if self.result.is_empty() {
                    return Err(
                        COPILOT_PROTOCOL.error("Copilot ACP completed without an agent message")
                    );
                }
                return Ok(CompletedPrompt {
                    result: self.result.clone(),
                    stop_reason,
                    usage: self.usage.clone(),
                });
            }
            self.handle_event(event, stdin)?;
        }
    }

    fn send_prompt(
        &mut self,
        stdin: &mut ChildStdin,
        session_id: &str,
        prompt: &str,
    ) -> Result<i64, SendableError> {
        let id = self.next_id;
        self.next_id += 1;
        send_request(
            stdin,
            id,
            "session/prompt",
            json!({
                "sessionId": session_id,
                "prompt": [{ "type": "text", "text": prompt }],
            }),
        )?;
        Ok(id)
    }

    fn next_event(
        &mut self,
        child: &mut std::process::Child,
        receiver: &mpsc::Receiver<Line>,
        mut control: Option<(&mut ChildStdin, &str)>,
    ) -> Result<Value, SendableError> {
        loop {
            if self.token.is_cancelled() {
                let _ = child.kill();
                let _ = child.wait();
                return Err(COPILOT_CANCELED.bare());
            }
            if self.started.elapsed() >= self.timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(COPILOT_TIMEOUT.error(format!(
                    "GitHub Copilot timed out after {} seconds",
                    self.timeout.as_secs()
                )));
            }
            match receiver.recv_timeout(Duration::from_millis(20)) {
                Ok(line) if line.stream == "stderr" => {
                    append_bounded(&mut self.stderr, &line.content);
                    self.emit_chunk("stderr", line.content);
                }
                Ok(line) => {
                    if line.truncated {
                        return Err(COPILOT_PROTOCOL.error("Copilot emitted an oversized ACP line"));
                    }
                    self.events += 1;
                    self.bytes = self.bytes.saturating_add(line.content.len());
                    if self.events > MAX_EVENTS || self.bytes > MAX_EVENT_BYTES {
                        return Err(COPILOT_PROTOCOL.error("Copilot ACP exceeded its event limits"));
                    }
                    return serde_json::from_str(&line.content).map_err(|error| {
                        COPILOT_PROTOCOL.error(format!("invalid Copilot ACP message: {error}"))
                    });
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if let Some((stdin, session_id)) = control.as_mut() {
                        self.drain_controls(stdin, session_id)?;
                    }
                    if let Some(status) = child
                        .try_wait()
                        .map_err(|error| Box::new(error) as SendableError)?
                    {
                        return Err(COPILOT_EXIT_CODE
                            .error(format!("Copilot ACP exited with {status}: {}", self.stderr)));
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(COPILOT_PROTOCOL.error("Copilot ACP closed its output stream"));
                }
            }
        }
    }

    fn handle_event(&mut self, event: Value, stdin: &mut ChildStdin) -> Result<(), SendableError> {
        if event.get("method").and_then(Value::as_str) == Some("session/request_permission")
            && event.get("id").is_some()
        {
            let id = event.get("id").cloned().unwrap_or(Value::Null);
            send_value(
                stdin,
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": { "outcome": { "outcome": "cancelled" } },
                }),
            )?;
            self.emit_progress("copilot.permission_denied", event);
            return Ok(());
        }
        if event.get("method").is_some() && event.get("id").is_some() {
            let id = event.get("id").cloned().unwrap_or(Value::Null);
            send_value(
                stdin,
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": "Runinator does not implement this ACP client method" },
                }),
            )?;
            return Ok(());
        }
        let Some(method) = event.get("method").and_then(Value::as_str) else {
            return Ok(());
        };
        let params = event.get("params").cloned().unwrap_or(Value::Null);
        self.emit_progress(
            &format!("copilot.{}", method.replace('/', ".")),
            params.clone(),
        );
        if method != "session/update" {
            return Ok(());
        }
        let update = params.get("update").unwrap_or(&params);
        match update.get("sessionUpdate").and_then(Value::as_str) {
            Some("agent_message_chunk") => {
                if let Some(text) = update.pointer("/content/text").and_then(Value::as_str) {
                    self.result.push_str(text);
                }
            }
            Some("usage_update") => self.usage = update.clone(),
            _ => {}
        }
        Ok(())
    }

    fn drain_controls(
        &mut self,
        stdin: &mut ChildStdin,
        session_id: &str,
    ) -> Result<(), SendableError> {
        let Some(receiver) = self.controls.as_ref() else {
            return Ok(());
        };
        loop {
            match receiver.try_recv() {
                Ok(ProviderTerminalControl::Input { data }) => {
                    send_notification(stdin, "session/cancel", json!({ "sessionId": session_id }))?;
                    self.pending_prompts.push_back(data.clone());
                    self.emit_progress("copilot.steering", json!({ "message": data }));
                }
                Ok(ProviderTerminalControl::Eof) => {
                    self.controls = None;
                    self.emit_progress("copilot.steering_closed", json!({}));
                    return Ok(());
                }
                Ok(ProviderTerminalControl::Resize { cols, rows }) => {
                    self.emit_progress(
                        "copilot.resize_ignored",
                        json!({ "cols": cols, "rows": rows }),
                    );
                }
                Err(mpsc::TryRecvError::Empty) | Err(mpsc::TryRecvError::Disconnected) => {
                    return Ok(());
                }
            }
        }
    }

    fn emit_progress(&self, kind: &str, payload: Value) {
        if let Some(sink) = &self.sink {
            sink.emit(ProviderExecutionEvent::Progress {
                kind: kind.into(),
                payload,
            });
        }
    }

    fn emit_chunk(&self, stream: &str, content: String) {
        if let Some(sink) = &self.sink {
            sink.emit(ProviderExecutionEvent::Chunk {
                stream: stream.into(),
                content,
            });
        }
    }
}
