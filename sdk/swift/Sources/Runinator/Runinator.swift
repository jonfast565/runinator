import Foundation

public struct ProviderError: Error, CustomStringConvertible {
 public let code: String
 public let key: String
 public let description: String
 public init(_ code: String, _ key: String, _ message: String) {self.code = code; self.key = key; self.description = message}
 static func invalid(_ message: String) -> ProviderError {ProviderError("FUNC001", "packages.invalid_request", message)}
}
public struct ErrorDescriptor {
 public let code: String
 public let key: String
 public let summary: String
 public init(code: String, key: String, summary: String) {self.code = code; self.key = key; self.summary = summary}
 public func error(_ detail: String? = nil) -> ProviderError {ProviderError(code, key, detail.map {summary + ": " + $0} ?? summary)}
}
public struct InvocationRequest: Codable, Sendable {
 public let timeout_secs: Double
 public let artifact_dir: String
 public let events_jsonl_path: String
 public let workspace_path: String?
 public let idempotency_key: String?
 public init(timeoutSeconds: Double, artifactDirectory: String, eventsPath: String, workspace: String? = nil, idempotencyKey: String? = nil) {
  timeout_secs = timeoutSeconds; artifact_dir = artifactDirectory; events_jsonl_path = eventsPath; workspace_path = workspace; idempotency_key = idempotencyKey
 }
}
public struct ProcessRequest {
 public let argv: [String]
 public let cwd: String?
 public let environment: [String: String]
 public let removeEnvironment: [String]
 public init(argv: [String], cwd: String? = nil, environment: [String: String] = [:], removeEnvironment: [String] = []) {
  self.argv = argv; self.cwd = cwd; self.environment = environment; self.removeEnvironment = removeEnvironment
 }
}
public struct ProcessResult: Codable {
 public let stdout: String
 public let stderr: String
 public let status: Int
}
public final class Context {
 public let request: InvocationRequest
 let started = DispatchTime.now().uptimeNanoseconds
 let emitFrame: (Data) throws -> Void
 let lock = NSLock()
 public init(_ request: InvocationRequest, emit: ((Data) throws -> Void)? = nil) {
  self.request = request
  emitFrame = emit ?? {bytes in FileHandle.standardOutput.write(bytes); FileHandle.standardOutput.write(Data([10]))}
 }
 public var workspace: String? {request.workspace_path}
 public var idempotencyKey: String? {request.idempotency_key}
 public var deadlineSeconds: Double {get throws {
  let remaining = request.timeout_secs - Double(DispatchTime.now().uptimeNanoseconds - started) / 1_000_000_000
  if !remaining.isFinite || remaining <= 0 {throw ProviderError("FUNC005", "packages.invocation_timeout", "invocation deadline expired")}
  return remaining
 }}
 var directory: URL {URL(fileURLWithPath: request.events_jsonl_path).deletingLastPathComponent()}
 public func checkpoint() throws {
  if FileManager.default.fileExists(atPath: directory.appendingPathComponent("cancel.signal").path) {throw ProviderError("FUNC006", "packages.invocation_canceled", "invocation canceled")}
  _ = try deadlineSeconds
 }
 public func operationKey(_ explicit: String? = nil) throws -> String {
  guard let key = explicit ?? idempotencyKey, !key.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else {throw ProviderError.invalid("an idempotency key is required")}
  return key
 }
 func send(_ frame: [String: Any]) throws {
  let encoded = try JSONSerialization.data(withJSONObject: frame, options: [.fragmentsAllowed])
  lock.lock(); defer {lock.unlock()}; try emitFrame(encoded)
 }
 public func emit(_ event: [String: Any]) throws {try checkpoint(); try send(["protocol": 1, "kind": "event", "event": event])}
 public func message(_ text: String) throws {try emit(["type": "message", "message": text])}
 public func progress(_ kind: String, payload: Any = NSNull()) throws {try emit(["type": "progress", "kind": kind, "payload": payload])}
 public func artifact(_ name: String, content: Data, mimeType: String = "application/octet-stream", metadata: [String: Any] = [:]) throws -> String {
  guard !name.isEmpty, name != ".", name != "..", !name.contains("/"), !name.contains("\\"), !name.contains("\0") else {throw ProviderError.invalid("artifact name must be a filename")}
  try checkpoint()
  let root = URL(fileURLWithPath: request.artifact_dir)
  try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
  let target = root.appendingPathComponent(name)
  try content.write(to: target, options: [.withoutOverwriting])
  try emit(["type": "artifact", "name": name, "uri": target.path, "size_bytes": content.count, "mime_type": mimeType, "metadata": metadata])
  return target.path
 }
 public func exec(_ process: ProcessRequest) throws -> ProcessResult {
  try checkpoint()
  guard !process.argv.isEmpty, !process.argv.contains(where: {$0.contains("\0")}) else {throw ProviderError.invalid("invalid argv")}
  let id = UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased()
  let response = directory.appendingPathComponent("host-\(id).json")
  try send(["protocol": 1, "kind": "host_request", "id": id, "service": "process", "argv": process.argv,
    "cwd": process.cwd as Any? ?? NSNull(), "environment": process.environment, "remove_environment": process.removeEnvironment])
  while !FileManager.default.fileExists(atPath: response.path) {try checkpoint(); Thread.sleep(forTimeInterval: min(0.02, try deadlineSeconds))}
  try checkpoint()
  let file = try FileHandle(forReadingFrom: response); defer {try? file.close(); try? FileManager.default.removeItem(at: response)}
  let bytes = try file.read(upToCount: 8 * 1024 * 1024 + 1) ?? Data()
  guard bytes.count <= 8 * 1024 * 1024 else {throw ProviderError.invalid("host response exceeded 8 MiB")}
  guard let frame = try JSONSerialization.jsonObject(with: bytes) as? [String: Any], frame["protocol"] as? Int == 1,
    frame["kind"] as? String == "host_response", frame["id"] as? String == id else {throw ProviderError.invalid("invalid host response frame")}
  if let error = frame["error"] as? String {throw ProviderError("FUNC004", "packages.reported_error", error)}
  let result = try JSONSerialization.data(withJSONObject: frame["result"] ?? NSNull())
  return try JSONDecoder().decode(ProcessResult.self, from: result)
 }
}
public final class Registry {
 var actions: [String: (Data, Context) throws -> Any] = [:]
 public init() {}
 public func register<I: Decodable, O: Encodable>(_ name: String, handler: @escaping (I, Context) throws -> O) throws {
  guard actions[name] == nil else {throw ProviderError.invalid("duplicate export \(name)")}
  actions[name] = {data, context in
   let input: I
   do {input = try JSONDecoder().decode(I.self, from: data)} catch {throw ProviderError.invalid(String(describing: error))}
   let result = try handler(input, context)
   let encoded: Data
   do {encoded = try JSONEncoder().encode(result)} catch {throw ProviderError("FUNC007", "packages.invalid_output", String(describing: error))}
   let value = try JSONSerialization.jsonObject(with: encoded, options: [.fragmentsAllowed])
   return value is [String: Any] ? value : value is NSNull ? [:] : ["result": value]
  }
 }
 public func invoke(_ handler: String, payload: Data) throws -> Any {
  guard let envelope = try JSONSerialization.jsonObject(with: payload) as? [String: Any], envelope["protocol"] as? Int == 1,
   envelope["kind"] as? String == "invoke", let context = envelope["context"] as? [String: Any], let request = context["request"] else {throw ProviderError.invalid("unsupported invocation protocol")}
  guard let action = actions[handler] else {throw ProviderError.invalid("unknown export \(handler)")}
  let requestData = try JSONSerialization.data(withJSONObject: request)
  let services = Context(try JSONDecoder().decode(InvocationRequest.self, from: requestData))
  let input = try JSONSerialization.data(withJSONObject: envelope["input"] ?? NSNull(), options: [.fragmentsAllowed])
  return try action(input, services)
 }
 public func run() throws {
  let environment = ProcessInfo.processInfo.environment
  guard let output = environment["RUNINATOR_OUTPUT"] else {throw ProviderError.invalid("RUNINATOR_OUTPUT is required")}
  do {
   guard let input = environment["RUNINATOR_INPUT"] else {throw ProviderError.invalid("RUNINATOR_INPUT is required")}
   let file = try FileHandle(forReadingFrom: URL(fileURLWithPath: input)); defer {try? file.close()}
   let bytes = try file.read(upToCount: 8 * 1024 * 1024 + 1) ?? Data()
   guard bytes.count <= 8 * 1024 * 1024 else {throw ProviderError.invalid("input exceeded 8 MiB")}
   let value = try invoke(environment["RUNINATOR_HANDLER"] ?? "", payload: bytes)
   try JSONSerialization.data(withJSONObject: value, options: [.fragmentsAllowed]).write(to: URL(fileURLWithPath: output))
  } catch {
   let provider = error as? ProviderError
   let target = URL(fileURLWithPath: output).deletingLastPathComponent().appendingPathComponent("error.json")
   let temporary = target.appendingPathExtension("partial")
   let frame: [String: Any] = ["protocol": 1, "kind": "error", "code": provider?.code ?? "FUNC004", "key": provider?.key ?? "packages.reported_error", "message": String(String(describing: error).prefix(8192))]
   try JSONSerialization.data(withJSONObject: frame).write(to: temporary)
   if FileManager.default.fileExists(atPath: target.path) {try FileManager.default.removeItem(at: target)}
   try FileManager.default.moveItem(at: temporary, to: target)
   throw error
  }
 }
}
