use runinator_platform::process_runner::{
    ProcessFailure, ProcessRequest, ProcessResult, ProcessRunner,
};

pub(super) struct CredentialRunner {
    pub(super) failure: Option<&'static str>,
}

impl ProcessRunner for CredentialRunner {
    fn run(&self, request: ProcessRequest<'_>) -> Result<ProcessResult, ProcessFailure> {
        assert_eq!(request.timeout.as_secs(), 2);
        assert!(request.input.is_none());
        assert!(request.sink.is_none());
        assert_eq!(
            request
                .command
                .get_args()
                .map(|arg| arg.to_str().unwrap())
                .collect::<Vec<_>>(),
            ["configure", "export-credentials", "--format", "process"]
        );
        let environment = request
            .command
            .get_envs()
            .collect::<std::collections::BTreeMap<_, _>>();
        assert_eq!(
            environment[std::ffi::OsStr::new("HOME")],
            Some(std::ffi::OsStr::new("/profile/home"))
        );
        match self.failure {
            Some("canceled") => return Err(ProcessFailure::Canceled),
            Some("timeout") => return Err(ProcessFailure::TimedOut),
            _ => {}
        }
        #[cfg(unix)]
        let status = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        Ok(ProcessResult {
            status,
            output: runinator_platform::process_capture::ProcessOutput {
                stdout: r#"{"AccessKeyId":"fixture-key","SecretAccessKey":"fixture-secret","SessionToken":"fixture-session"}"#.into(),
                stderr: String::new(),
            },
        })
    }
}
