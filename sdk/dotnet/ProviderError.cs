namespace Runinator;
public sealed class ProviderError(string code, string key, string message) : Exception(message) {
 public string Code {get;} = code;
 public string Key {get;} = key;
 internal static ProviderError Invalid(string message) => new("FUNC001", "packages.invalid_request", message);
}
public sealed record ErrorDescriptor(string Code, string Key, string Summary) {
 public ProviderError Error(string? detail = null) => new(Code, Key, detail is null ? Summary : $"{Summary}: {detail}");
}
[AttributeUsage(AttributeTargets.Method)]
public sealed class ExportAttribute : Attribute;
