using System.Text.Json;
using System.Text.Json.Serialization;
namespace Runinator;

public sealed class Registry {
 public static readonly JsonSerializerOptions JsonOptions = new() {
  PropertyNamingPolicy = JsonNamingPolicy.SnakeCaseLower,
  RespectRequiredConstructorParameters = true,
  RespectNullableAnnotations = true,
  UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow,
  Converters = {new JsonStringEnumConverter(JsonNamingPolicy.SnakeCaseLower)}
 };
 readonly Dictionary<string, Func<JsonElement, Context, Task<object?>>> actions = new();
 public void Register<I,O>(string name, Func<I,Context,O> handler) => RegisterAsync<I,O>(name, (input, context) => Task.FromResult(handler(input,context)));
 public void RegisterAsync<I,O>(string name, Func<I,Context,Task<O>> handler) {
  if (!actions.TryAdd(name, async (input, context) => {
   try {
    var value = input.Deserialize<I>(JsonOptions) ?? throw ProviderError.Invalid("input must not be null");
    return await handler(value,context);
   } catch(JsonException error) {throw ProviderError.Invalid(error.Message);}
  })) throw ProviderError.Invalid($"duplicate export {name}");
 }
 public async Task<object> InvokeAsync(string handler, JsonElement payload, JsonElement? manifest = null) {
  if (payload.GetProperty("protocol").GetInt32() != 1 || payload.GetProperty("kind").GetString() != "invoke")
   throw ProviderError.Invalid("unsupported invocation protocol");
  if (!actions.TryGetValue(handler, out var action)) throw ProviderError.Invalid($"unknown export {handler}");
  var request = payload.GetProperty("context").GetProperty("request").Deserialize<InvocationRequest>(new JsonSerializerOptions {PropertyNameCaseInsensitive = false})
   ?? throw ProviderError.Invalid("missing request context");
  var input = payload.GetProperty("input");
  JsonElement? declaration = manifest?.GetProperty("exports").EnumerateArray().Single(item=>item.GetProperty("handler").GetString()==handler);
  if(declaration is { } contract) input=Schema.Validate(Schema.Record(contract.GetProperty("input"),true),input);
  var result = await action(input, new Context(request));
  if (result is null && (declaration is null || declaration.Value.GetProperty("output").GetArrayLength()==0)) return new {};
  JsonElement encoded;
  try {encoded = JsonSerializer.SerializeToElement(result,JsonOptions);}
  catch(Exception error) when(error is JsonException or ArgumentException) {throw new ProviderError("FUNC007", "packages.invalid_output", error.Message);}
  object wire = encoded.ValueKind == JsonValueKind.Object ? result! : new {result};
  if(declaration is { } outputContract) {
   try {Schema.Validate(Schema.Record(outputContract.GetProperty("output"),false),JsonSerializer.SerializeToElement(wire,JsonOptions));}
   catch(ProviderError error) {throw new ProviderError("FUNC007", "packages.invalid_output", error.Message);}
  }
  return wire;
 }
 public async Task RunAsync() {
  var output = Environment.GetEnvironmentVariable("RUNINATOR_OUTPUT") ?? throw ProviderError.Invalid("RUNINATOR_OUTPUT is required");
  try {
   var input = Environment.GetEnvironmentVariable("RUNINATOR_INPUT") ?? throw ProviderError.Invalid("RUNINATOR_INPUT is required");
   if (new FileInfo(input).Length > 8 * 1024 * 1024) throw ProviderError.Invalid("invocation input exceeded 8 MiB");
   using var document = JsonDocument.Parse(await File.ReadAllBytesAsync(input));
   using var manifest = JsonDocument.Parse(await File.ReadAllBytesAsync(Path.Combine(Environment.GetEnvironmentVariable("RUNINATOR_PACKAGE")!,"runinator-package.json")));
   var result = await InvokeAsync(Environment.GetEnvironmentVariable("RUNINATOR_HANDLER") ?? "",document.RootElement,manifest.RootElement);
   await File.WriteAllTextAsync(output, JsonSerializer.Serialize(result,JsonOptions));
  } catch(Exception error) {
   var provider = error as ProviderError;
   var target = Path.Combine(Path.GetDirectoryName(output)!,"error.json");
   var message = error.Message.Length > 8192 ? error.Message[..8192] : error.Message;
   await File.WriteAllTextAsync(target+".partial",JsonSerializer.Serialize(new {protocol=1,kind="error",code=provider?.Code ?? "FUNC004",key=provider?.Key ?? "packages.reported_error",message}));
   File.Move(target+".partial",target,true);
   throw;
  }
 }
}
