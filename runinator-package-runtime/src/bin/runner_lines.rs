use runinator_sandbox::{LineSink, Stream};
use std::io::Write;

pub struct RunnerLines;
impl LineSink for RunnerLines {
    fn line(&self, stream: Stream, text: &str) {
        if std::env::var("RUNINATOR_RUNNER_FRAMED_LOGS").as_deref() == Ok("true") {
            let frame =
                serde_json::json!({"runner_protocol":1,"stream":stream.as_str(),"line":text});
            let mut output = std::io::stdout().lock();
            let _ = writeln!(output, "{frame}");
            let _ = output.flush();
            return;
        }
        if stream == Stream::Stderr {
            let _ = writeln!(std::io::stderr().lock(), "{text}");
        } else {
            let mut output = std::io::stdout().lock();
            let _ = writeln!(output, "{text}");
            let _ = output.flush();
        }
    }
}
