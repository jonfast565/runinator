use runinator_platform::process_runner::{
    ProcessFailure, ProcessRequest, ProcessResult, ProcessRunner,
};

pub(super) enum PollRunner {
    Success,
    Oversized,
    Timeout,
}

impl ProcessRunner for PollRunner {
    fn run(&self, request: ProcessRequest<'_>) -> Result<ProcessResult, ProcessFailure> {
        assert_eq!(request.timeout.as_secs(), 7);
        assert!(request.input.is_none());
        if matches!(self, Self::Timeout) {
            return Err(ProcessFailure::TimedOut);
        }
        let paths = request.command.get_args().collect::<Vec<_>>();
        let response = std::path::Path::new(paths[3]);
        if matches!(self, Self::Oversized) {
            std::fs::File::create(response)
                .unwrap()
                .set_len(1024 * 1024 + 1)
                .unwrap();
        } else {
            let input: serde_json::Value =
                serde_json::from_slice(&std::fs::read(paths[2]).unwrap()).unwrap();
            assert_eq!(input["cursor"], 42);
            std::fs::write(response, b"{\"events\":[]}").unwrap();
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
            output: Default::default(),
        })
    }
}
