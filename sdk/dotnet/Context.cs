using System.Diagnostics;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace Runinator;

public sealed record InvocationRequest(
 [property: JsonPropertyName("timeout_secs")] double TimeoutSeconds,
 [property: JsonPropertyName("artifact_dir")] string ArtifactDirectory,
 [property: JsonPropertyName("events_jsonl_path")] string EventsPath,
 [property: JsonPropertyName("workspace_path")] string? Workspace = null,
 [property: JsonPropertyName("idempotency_key")] string? IdempotencyKey = null);

public sealed record ProcessRequest(string[] Argv, string? Cwd = null,
 IReadOnlyDictionary<string, string>? Environment = null, string[]? RemoveEnvironment = null);
public sealed record ProcessResult(
 [property: JsonPropertyName("stdout")] string Stdout,
 [property: JsonPropertyName("stderr")] string Stderr,
 [property: JsonPropertyName("status")] int Status);
public sealed record ArtifactOptions(string MimeType = "application/octet-stream", object? Metadata = null);

public sealed class Context {
 readonly Stopwatch clock = Stopwatch.StartNew();
 readonly Action<string> emit;
 readonly object gate = new();
 public InvocationRequest Request {get;}
 public string? Workspace => Request.Workspace;
 public string? IdempotencyKey => Request.IdempotencyKey;
 public Context(InvocationRequest request, Action<string>? emit = null) {
  Request = request;
  this.emit = emit ?? Console.WriteLine;
 }
 public double DeadlineSeconds {
  get {
   var remaining = Request.TimeoutSeconds - clock.Elapsed.TotalSeconds;
   if (!double.IsFinite(remaining) || remaining <= 0) throw new ProviderError("FUNC005", "packages.invocation_timeout", "invocation deadline expired");
   return remaining;
  }
 }
 public void Checkpoint() {
  if (!string.IsNullOrEmpty(Request.EventsPath) && File.Exists(Path.Combine(Path.GetDirectoryName(Request.EventsPath)!, "cancel.signal")))
   throw new ProviderError("FUNC006", "packages.invocation_canceled", "invocation canceled");
  _ = DeadlineSeconds;
 }
 public string OperationKey(string? explicitKey = null) {
  var key = explicitKey ?? IdempotencyKey;
  if (string.IsNullOrWhiteSpace(key)) throw ProviderError.Invalid("an idempotency key is required");
  return key;
 }
 void Send(object frame) {lock(gate) emit(JsonSerializer.Serialize(frame, Registry.JsonOptions));}
 public void Emit(object value) {Checkpoint(); Send(new {protocol = 1, kind = "event", @event = value});}
 public void Message(string message) => Emit(new {type = "message", message});
 public void Progress(string kind, object? payload = null) => Emit(new {type = "progress", kind, payload});
 public string Artifact(string name, ReadOnlySpan<byte> content, ArtifactOptions? options = null) {
  if (string.IsNullOrEmpty(name) || name is "." or ".." || name.IndexOfAny(['/', '\\', '\0']) >= 0)
   throw ProviderError.Invalid("artifact name must be a filename");
  Checkpoint();
  Directory.CreateDirectory(Request.ArtifactDirectory);
  var target = Path.Combine(Request.ArtifactDirectory, name);
  using(var file = new FileStream(target, FileMode.CreateNew, FileAccess.Write)) file.Write(content);
  options ??= new();
  Emit(new {type = "artifact", name, uri = target, size_bytes = content.Length,
   mime_type = options.MimeType, metadata = options.Metadata ?? new {}});
  return target;
 }
 public async Task<ProcessResult> ExecAsync(ProcessRequest request, CancellationToken cancellation = default) {
  Checkpoint();
  if (request.Argv.Length == 0 || request.Argv.Any(arg => arg.Contains('\0'))) throw ProviderError.Invalid("invalid argv");
  var id = Guid.NewGuid().ToString("N");
  var target = Path.Combine(Path.GetDirectoryName(Request.EventsPath)!, $"host-{id}.json");
  Send(new {protocol = 1, kind = "host_request", id, service = "process", argv = request.Argv, cwd = request.Cwd,
   environment = request.Environment ?? new Dictionary<string,string>(), remove_environment = request.RemoveEnvironment ?? []});
  while(!File.Exists(target)) {Checkpoint(); await Task.Delay(TimeSpan.FromMilliseconds(Math.Min(20, DeadlineSeconds * 1000)), cancellation);}
  Checkpoint();
  using var file = File.OpenRead(target);
  if (file.Length > 8 * 1024 * 1024) throw ProviderError.Invalid("host response exceeded 8 MiB");
  using var document = await JsonDocument.ParseAsync(file, cancellationToken: cancellation);
  var frame = document.RootElement;
  if (frame.GetProperty("protocol").GetInt32() != 1 || frame.GetProperty("kind").GetString() != "host_response" || frame.GetProperty("id").GetString() != id)
   throw ProviderError.Invalid("invalid host response frame");
  file.Close(); File.Delete(target);
  if (frame.TryGetProperty("error", out var error)) throw new ProviderError("FUNC004", "packages.reported_error", error.GetString() ?? "host service failed");
  return frame.GetProperty("result").Deserialize<ProcessResult>(Registry.JsonOptions) ?? throw ProviderError.Invalid("host response missing result");
 }
}
