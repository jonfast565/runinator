using System.Text.Json;
namespace Runinator;

public static class Schema {
 public static JsonElement Record(JsonElement fields, bool input) {
  var properties = new Dictionary<string,object?>();
  foreach(var field in fields.EnumerateArray()) {
   var value = new Dictionary<string,object?> {{"ty",field.GetProperty("type")},{"required",!input || field.TryGetProperty("required",out var required) && required.GetBoolean()}};
   if(field.TryGetProperty("default_value",out var fallback)) value["default_value"] = fallback;
   properties.Add(field.GetProperty("name").GetString()!,value);
  }
  return JsonSerializer.SerializeToElement(new {type="struct",fields=properties});
 }
 public static JsonElement Validate(JsonElement type, JsonElement value) {
  var tag = type.GetProperty("type").GetString();
  bool valid = tag switch {
   "any" => true, "null" => value.ValueKind==JsonValueKind.Null,
   "string" => value.ValueKind==JsonValueKind.String,
   "boolean" => value.ValueKind is JsonValueKind.True or JsonValueKind.False,
   "integer" => value.ValueKind==JsonValueKind.Number && value.TryGetInt64(out _),
   "number" => value.ValueKind==JsonValueKind.Number && value.TryGetDouble(out var number) && double.IsFinite(number),
   "enum" => type.GetProperty("values").EnumerateArray().Any(item=>JsonElement.DeepEquals(item,value)), _ => false
  };
  if(valid) return value.Clone();
  if(tag=="union") {
   foreach(var variant in type.GetProperty("variants").EnumerateArray()) {
    try{return Validate(variant,value);}catch(ProviderError){}
   }
  }
  if(tag=="array" && value.ValueKind==JsonValueKind.Array) {
   return JsonSerializer.SerializeToElement(value.EnumerateArray().Select(item=>Validate(type.GetProperty("items"),item)).ToArray());
  }
  if(tag is "struct" or "map" && value.ValueKind==JsonValueKind.Object) {
   var result = new Dictionary<string,JsonElement>();
   var fields = type.TryGetProperty("fields",out var declared) ? declared : JsonSerializer.SerializeToElement(new {});
   foreach(var field in fields.EnumerateObject()) {
    if(value.TryGetProperty(field.Name,out _)) continue;
    if(field.Value.TryGetProperty("default_value",out var fallback)) result[field.Name] = Validate(field.Value.GetProperty("ty"),fallback);
    else if(field.Value.TryGetProperty("required",out var required) && required.GetBoolean()) throw ProviderError.Invalid($"missing field {field.Name}");
   }
   foreach(var property in value.EnumerateObject()) {
    JsonElement inner;
    if(tag=="map") inner=type.GetProperty("values");
    else if(fields.TryGetProperty(property.Name,out var field)) inner=field.GetProperty("ty");
    else if(!type.TryGetProperty("additional",out inner)) throw ProviderError.Invalid($"unknown field {property.Name}");
    result[property.Name]=Validate(inner,property.Value);
   }
   return JsonSerializer.SerializeToElement(result);
  }
  throw ProviderError.Invalid($"value does not match {tag}");
 }
}
