use crate::errors::TRANSFER;
use k8s_openapi::api::core::v1::Pod;
use kube::{Api, api::AttachParams};
use runinator_platform::{cancellation_token::CancellationToken, errors::SendableError};
use std::{fs::File, path::Path, time::Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

pub(crate) struct ExecSession<'a> {
    pub api: &'a Api<Pod>,
    pub pod: &'a str,
    pub deadline: Instant,
    pub token: &'a CancellationToken,
}
impl<'a> ExecSession<'a> {
    pub fn new(
        api: &'a Api<Pod>,
        pod: &'a str,
        deadline: Instant,
        token: &'a CancellationToken,
    ) -> Self {
        Self {
            api,
            pod,
            deadline,
            token,
        }
    }
    pub async fn run(
        &self,
        command: &[String],
        input: Option<File>,
        output: &Path,
        max_bytes: u64,
    ) -> Result<(), SendableError> {
        crate::session::check(self.deadline, self.token)?;
        let mut process = crate::session::bounded(
            self.api.exec(
                self.pod,
                command.to_vec(),
                &AttachParams::default()
                    .container("payload")
                    .stdin(input.is_some())
                    .stdout(true)
                    .stderr(true),
            ),
            self.deadline,
            self.token,
        )
        .await?;
        let mut stdin = process.stdin();
        let mut stdout = process
            .stdout()
            .ok_or_else(|| TRANSFER.error("exec has no stdout"))?;
        let mut stderr = process
            .stderr()
            .ok_or_else(|| TRANSFER.error("exec has no stderr"))?;
        let status = process
            .take_status()
            .ok_or_else(|| TRANSFER.error("exec has no status"))?;
        if input.is_some() && stdin.is_none() {
            return Err(TRANSFER.error("exec has no stdin"));
        }
        let parent = output
            .parent()
            .ok_or_else(|| TRANSFER.error("transfer destination has no parent"))?;
        let temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(|error| TRANSFER.error(error))?;
        let mut destination =
            tokio::fs::File::from_std(temporary.reopen().map_err(|error| TRANSFER.error(error))?);
        let transfer = async {
            let write = async {
                if let (Some(input), Some(stdin)) = (input, stdin.as_mut()) {
                    tokio::io::copy(&mut tokio::fs::File::from_std(input), stdin)
                        .await
                        .map_err(|error| TRANSFER.error(error))?;
                    stdin
                        .shutdown()
                        .await
                        .map_err(|error| TRANSFER.error(error))?;
                }
                Ok::<_, SendableError>(())
            };
            let read = async {
                let mut count = 0u64;
                let mut buffer = [0u8; 65536];
                loop {
                    let length = stdout
                        .read(&mut buffer)
                        .await
                        .map_err(|error| TRANSFER.error(error))?;
                    if length == 0 {
                        break;
                    }
                    count = count
                        .checked_add(length as u64)
                        .ok_or_else(|| TRANSFER.error("transfer size overflow"))?;
                    if count > max_bytes {
                        return Err(TRANSFER.error("exec transfer exceeds its byte budget"));
                    }
                    destination
                        .write_all(&buffer[..length])
                        .await
                        .map_err(|error| TRANSFER.error(error))?;
                }
                Ok::<_, SendableError>(())
            };
            let drain = async {
                let mut bytes = 0usize;
                let mut buffer = [0u8; 4096];
                loop {
                    let length = stderr
                        .read(&mut buffer)
                        .await
                        .map_err(|error| TRANSFER.error(error))?;
                    if length == 0 {
                        break;
                    }
                    bytes = bytes.saturating_add(length);
                    if bytes > 65536 {
                        return Err(TRANSFER.error("exec diagnostics exceed byte budget"));
                    }
                }
                Ok::<_, SendableError>(())
            };
            tokio::try_join!(write, read, drain)?;
            let status = status
                .await
                .ok_or_else(|| TRANSFER.error("exec status was lost"))?;
            if status.status.as_deref() != Some("Success") {
                return Err(TRANSFER.error(
                    status
                        .message
                        .unwrap_or_else(|| "runner operation failed".into()),
                ));
            }
            Ok(())
        };
        tokio::select! {
            biased;
            _ = self.token.cancelled() => Err(runinator_package_runtime::errors::INVOCATION_CANCELED.error("Kubernetes exec canceled")),
            _ = tokio::time::sleep(self.deadline.saturating_duration_since(Instant::now())) => Err(runinator_package_runtime::errors::INVOCATION_TIMEOUT.error("Kubernetes exec deadline expired")),
            result = transfer => result,
        }?;
        destination
            .flush()
            .await
            .map_err(|error| TRANSFER.error(error))?;
        drop(destination);
        temporary
            .persist(output)
            .map_err(|error| TRANSFER.error(error.error))?;
        Ok(())
    }
}
