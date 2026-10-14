def fail($at;$message): error($at+": "+$message);
def check($schema;$value;$at):
 ($schema.type) as $type |
 if $type == "any" then $value
 elif $type == "null" then if $value == null then $value else fail($at;"expected null") end
 elif $type == "string" or $type == "boolean" then if ($value|type)==$type then $value else fail($at;"expected "+$type) end
 elif $type == "number" or $type == "integer" then
  if ($value|type)=="number" and ($value|isfinite) and ($type=="number" or ($value|floor)==$value) then $value else fail($at;"expected "+$type) end
 elif $type == "enum" then if ($schema.values|index($value)) != null then $value else fail($at;"unknown enum value") end
 elif $type == "union" then
  [ $schema.variants[] | try {value:check(.;$value;$at)} catch empty ] as $matches |
  if ($matches|length)>0 then $matches[0].value else fail($at;"no union variant matched") end
 elif $type == "array" then
  if ($value|type)!="array" then fail($at;"expected array") else [$value | to_entries[] | check($schema.items;.value;$at+"["+(.key|tostring)+"]")] end
 elif $type == "map" or $type == "struct" then
  if ($value|type)!="object" then fail($at;"expected object") else
   ($schema.fields // {}) as $fields |
   (reduce ($fields|to_entries[]) as $field ({};
    if ($value|has($field.key)) then .
    elif ($field.value|has("default_value")) then .[$field.key]=check($field.value.ty;$field.value.default_value;$at+"."+$field.key)
    elif $field.value.required then fail($at+"."+$field.key;"required field is missing") else . end)) as $defaults |
   reduce ($value|to_entries[]) as $field ($defaults;
    (if $type=="map" then $schema.values else $fields[$field.key].ty // $schema.additional end) as $inner |
    if $inner==null then fail($at+"."+$field.key;"unknown field") else .[$field.key]=check($inner;$field.value;$at+"."+$field.key) end)
  end
 else fail($at;"unsupported type "+$type) end;
check($schema;.;"value")
