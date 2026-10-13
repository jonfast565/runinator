use super::ForeignLanguageAdapter;

pub(super) static SWIFT: Swift = Swift;

pub(super) struct Swift;

impl ForeignLanguageAdapter for Swift {
    fn canonical(&self) -> &'static str {
        "swift"
    }

    fn source_filename(&self) -> &'static str {
        "foreign.swift"
    }

    fn runner_filename(&self) -> &'static str {
        ""
    }

    fn runner_source(&self) -> &'static str {
        ""
    }

    fn additional_files(&self) -> &'static [(&'static str, &'static str)] {
        &[("main.swift", SWIFT_MAIN)]
    }
}

const SWIFT_MAIN: &str = r#"import Foundation

let environment = ProcessInfo.processInfo.environment
let contextData = try Data(contentsOf: URL(fileURLWithPath: environment["RUNINATOR_CONTEXT"]!))
let context = try JSONSerialization.jsonObject(with: contextData, options: [.fragmentsAllowed])
let result = try main(context)
let outputData = try JSONSerialization.data(withJSONObject: result, options: [.fragmentsAllowed])
try outputData.write(to: URL(fileURLWithPath: environment["RUNINATOR_OUTPUT"]!))
"#;
