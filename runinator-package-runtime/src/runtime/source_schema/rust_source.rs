//! Passive Rust syntax inspection. Macro expansion and compilation are deliberately absent.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use syn::{Fields, GenericArgument, Item, PathArguments, Type, ext::IdentExt};

pub(super) struct RustSource {
    items: BTreeMap<String, Item>,
    files: BTreeMap<String, String>,
}

pub(super) fn infer(
    sources: &BTreeMap<String, String>,
    exports: &[Value],
    budget: &super::schema_budget::SchemaBudget,
) -> Result<Vec<Value>, String> {
    let mut source = RustSource {
        items: BTreeMap::new(),
        files: BTreeMap::new(),
    };
    for (path, text) in sources.iter().filter(|(path, _)| path.ends_with(".rs")) {
        budget.check()?;
        let file = syn::parse_file(text).map_err(|error| format!("{path}: {error}"))?;
        let module = path
            .trim_end_matches(".rs")
            .trim_start_matches("src/")
            .replace('/', "::");
        let module = module.trim_end_matches("::mod");
        let module = if matches!(module, "lib" | "main" | "mod") {
            ""
        } else {
            module
        };
        source.collect(module, path, file.items)?;
    }
    let mut result = Vec::new();
    for (name, item) in &source.items {
        budget.check()?;
        let Item::Fn(function) = item else {
            continue;
        };
        let symbol = function.sig.ident.unraw().to_string();
        let candidates: Vec<_> = exports
            .iter()
            .filter(|e| {
                e["handler"].as_str().is_some_and(|handler| {
                    handler.replace('.', "::") == *name
                        || handler == source.files[name] && e["name"] == symbol
                        || !handler.contains('/')
                            && !handler.ends_with(".rs")
                            && !source.items.contains_key(&handler.replace('.', "::"))
                            && handler.rsplit('.').next() == Some(symbol.as_str())
                })
            })
            .collect();
        let old = if candidates.len() > 1 {
            return Err(format!(
                "{name}: ambiguous Rust export; use a source contract"
            ));
        } else {
            candidates.first().copied()
        };
        if let Some(old) = old {
            let handler = old["handler"].as_str().unwrap();
            if handler.replace('.', "::") != *name
                && !handler.ends_with(".rs")
                && source
                    .items
                    .values()
                    .filter(|item| matches!(item, Item::Fn(f) if f.sig.ident.unraw() == symbol))
                    .count()
                    > 1
            {
                return Err(format!(
                    "{symbol}: ambiguous Rust handler; use a source contract"
                ));
            }
        }
        let marked = docs(&function.attrs).contains("@runinator-export");
        if old.is_none() && !marked {
            continue;
        }
        if !function.sig.generics.params.is_empty() {
            return Err(format!("{name}: generic exports require a source contract"));
        }
        let scope = name.rsplit_once("::").map_or("", |(scope, _)| scope);
        let mut parameters = Vec::new();
        for input in &function.sig.inputs {
            let syn::FnArg::Typed(input) = input else {
                return Err(format!("{name}: methods require a source contract"));
            };
            let syn::Pat::Ident(pattern) = input.pat.as_ref() else {
                return Err(format!(
                    "{name}: destructured arguments require a source contract"
                ));
            };
            let parameter = pattern.ident.unraw().to_string();

            let context_type = match input.ty.as_ref() {
                Type::Reference(reference) => reference.elem.as_ref(),
                other => other,
            };
            if matches!(context_type, Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == "Context"))
            {
                continue;
            }

            let ty = source.ty(&input.ty, scope, 0)?;
            if function.sig.inputs.len() <= 2
                && matches!(
                    parameter.as_str(),
                    "input" | "params" | "parameters" | "request"
                )
                && ty["type"] == "struct"
            {
                if ty.get("additional").is_some() {
                    return Err(format!(
                        "{name}: open input records require a source contract"
                    ));
                }
                for (field, schema) in ty["fields"].as_object().ok_or("input fields missing")? {
                    if schema["required"] == false && schema["ty"]["type"] != "union" {
                        return Err(format!(
                            "{name}.{field}: non-null Serde defaults require a source contract with a literal default"
                        ));
                    }
                    parameters.push(json!({"name": field, "type": schema["ty"], "required": schema["required"]}));
                }
            } else {
                parameters.push(json!({"name": parameter, "type": ty, "required": !nullable(&ty)}));
            }
        }
        let output = match &function.sig.output {
            syn::ReturnType::Default => json!({"type": "null"}),
            syn::ReturnType::Type(_, ty) => {
                let inner = match ty.as_ref() {
                    Type::Path(path)
                        if path
                            .path
                            .segments
                            .last()
                            .is_some_and(|part| part.ident == "Result") =>
                    {
                        let PathArguments::AngleBracketed(args) =
                            &path.path.segments.last().unwrap().arguments
                        else {
                            return Err("Result return requires type arguments".into());
                        };
                        args.args
                            .iter()
                            .find_map(|arg| {
                                if let GenericArgument::Type(ty) = arg {
                                    Some(ty)
                                } else {
                                    None
                                }
                            })
                            .ok_or("Result return type missing")?
                    }
                    _ => ty.as_ref(),
                };
                source.ty(inner, scope, 0)?
            }
        };
        let results: Vec<Value> = if output["type"] == "struct" {
            output["fields"]
                .as_object()
                .ok_or("return fields missing")?
                .iter()
                .map(|(name, field)| json!({"name": name, "type": field["ty"]}))
                .collect()
        } else if output["type"] == "null" {
            vec![]
        } else {
            vec![json!({"name": "result", "type": output})]
        };
        let description = docs(&function.attrs)
            .lines()
            .filter(|line| !line.contains("@runinator-export"))
            .collect::<Vec<_>>()
            .join("\n");
        result.push(json!({"name": old.and_then(|e| e.get("name")).cloned().unwrap_or(symbol.into()), "handler": old.and_then(|e| e.get("handler")).cloned().unwrap_or(source.files[name].clone().into()), "description": if description.is_empty() { Value::Null } else { description.into() }, "input": parameters, "output": results, "open_results": output.get("additional").is_some()}));
    }
    Ok(result)
}

impl RustSource {
    fn collect(&mut self, module: &str, path: &str, items: Vec<Item>) -> Result<(), String> {
        for item in items {
            let ident = match &item {
                Item::Struct(value) => value.ident.unraw().to_string(),
                Item::Enum(value) => value.ident.unraw().to_string(),
                Item::Type(value) => value.ident.unraw().to_string(),
                Item::Fn(value) => value.sig.ident.unraw().to_string(),
                Item::Mod(value) => {
                    if let Some((_, items)) = &value.content {
                        self.collect(
                            &qualify(module, &value.ident.unraw().to_string()),
                            path,
                            items.clone(),
                        )?;
                    }
                    continue;
                }
                _ => continue,
            };
            let name = qualify(module, &ident);
            self.files.insert(name.clone(), path.into());
            if self.items.insert(name.clone(), item).is_some() {
                return Err(format!(
                    "duplicate Rust item {name}; use a root runinator-api.rs contract"
                ));
            }
        }
        Ok(())
    }

    fn ty(&self, ty: &Type, scope: &str, depth: usize) -> Result<Value, String> {
        if depth > 32 {
            return Err("recursive or deeply nested Rust types require a source contract".into());
        }
        match ty {
            Type::Reference(value) => return self.ty(&value.elem, scope, depth + 1),
            Type::Slice(value) => {
                // Array and slice lengths do not affect the JSON contract.
                return Ok(
                    json!({"type": "array", "items": self.ty(&value.elem, scope, depth + 1)?}),
                );
            }
            Type::Array(value) => {
                return Ok(
                    json!({"type": "array", "items": self.ty(&value.elem, scope, depth + 1)?}),
                );
            }
            Type::Tuple(value) if value.elems.is_empty() => return Ok(json!({"type": "null"})),
            _ => (),
        }
        let Type::Path(path) = ty else {
            return Err("unsupported Rust type; add an explicit source contract".into());
        };
        let segment = path.path.segments.last().ok_or("empty Rust type")?;
        let name = segment.ident.unraw().to_string();
        let qualified_name = path
            .path
            .segments
            .iter()
            .map(|part| part.ident.unraw().to_string())
            .collect::<Vec<_>>()
            .join("::")
            .trim_start_matches("crate::")
            .to_owned();
        if [
            "String", "Vec", "Option", "Box", "Arc", "HashMap", "BTreeMap", "Value",
        ]
        .contains(&name.as_str())
            && (self.items.contains_key(&qualified_name)
                || path.path.segments.len() == 1 && self.items.contains_key(&qualify(scope, &name)))
        {
            return Err(format!(
                "shadowed Rust type {name} requires a source contract"
            ));
        }
        let primitives = [
            ("String", "string"),
            ("str", "string"),
            ("bool", "boolean"),
            ("f32", "number"),
            ("f64", "number"),
        ];
        if let Some((_, kind)) = primitives.iter().find(|(primitive, _)| *primitive == name) {
            return Ok(json!({"type": kind}));
        }
        if [
            "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize",
        ]
        .contains(&name.as_str())
        {
            return Ok(json!({"type": "integer"}));
        }
        if name == "Value"
            && path
                .path
                .segments
                .iter()
                .any(|part| part.ident == "serde_json" || part.ident == "value")
        {
            return Ok(json!({"type": "any"}));
        }
        if name == "Result" {
            return Err("Result parameters and record fields require a source contract for their tagged wire shape".into());
        }
        let args: Vec<_> = match &segment.arguments {
            PathArguments::AngleBracketed(args) => args
                .args
                .iter()
                .filter_map(|arg| {
                    if let GenericArgument::Type(ty) = arg {
                        Some(ty)
                    } else {
                        None
                    }
                })
                .collect(),
            _ => Vec::new(),
        };
        if ["Vec", "Option", "Box", "Arc"].contains(&name.as_str()) {
            let inner = self.ty(
                args.first().ok_or("container type argument missing")?,
                scope,
                depth + 1,
            )?;
            return Ok(match name.as_str() {
                "Vec" => json!({"type": "array", "items": inner}),
                "Option" => json!({"type": "union", "variants": [inner, {"type": "null"}]}),
                _ => inner,
            });
        }
        if matches!(name.as_str(), "HashMap" | "BTreeMap") {
            if args.len() != 2 || self.ty(args[0], scope, depth + 1)?["type"] != "string" {
                return Err("JSON map keys must be strings".into());
            }
            return Ok(json!({"type": "map", "values": self.ty(args[1], scope, depth + 1)?}));
        }
        let qualified = path
            .path
            .segments
            .iter()
            .map(|part| part.ident.unraw().to_string())
            .collect::<Vec<_>>()
            .join("::")
            .trim_start_matches("crate::")
            .to_owned();
        let matches: Vec<_> = self
            .items
            .iter()
            .filter(|(key, _)| **key == qualified || key.rsplit("::").next() == Some(name.as_str()))
            .collect();
        let absolute = path
            .path
            .segments
            .first()
            .is_some_and(|part| part.ident == "crate");
        let relative = if absolute {
            qualified.clone()
        } else if let Some(name) = qualified.strip_prefix("self::") {
            qualify(scope, name)
        } else if let Some(name) = qualified.strip_prefix("super::") {
            qualify(scope.rsplit_once("::").map_or("", |(scope, _)| scope), name)
        } else {
            qualify(scope, &qualified)
        };
        let (key, item) = if let Some(entry) = self
            .items
            .get_key_value(&relative)
            .or_else(|| self.items.get_key_value(&qualified))
        {
            entry
        } else if !qualified.contains("::") && !absolute && matches.len() == 1 {
            matches[0]
        } else {
            return Err(format!(
                "unknown or ambiguous Rust type {qualified}; use a qualified record or a source contract"
            ));
        };
        let scope = key.rsplit_once("::").map_or("", |(scope, _)| scope);
        match item {
            Item::Type(value) => self.ty(&value.ty, scope, depth + 1),
            Item::Struct(value) => {
                let Fields::Named(fields) = &value.fields else {
                    return Err("tuple structs require a source contract".into());
                };
                let mut rename_all = None;
                let mut default = false;
                serde_options(&value.attrs, |key, value| match key {
                    "rename_all" => rename_all = value,
                    "default" => default = true,
                    _ => (),
                })?;
                let mut result = serde_json::Map::new();
                let mut additional = None;
                for field in &fields.named {
                    let mut name = field
                        .ident
                        .as_ref()
                        .ok_or("unnamed field")?
                        .unraw()
                        .to_string();
                    if let Some(rule) = &rename_all {
                        name = rename_field(&name, rule)?;
                    }
                    let mut required = !default;
                    let mut flatten = false;
                    let mut skip = false;
                    serde_options(&field.attrs, |key, value| match key {
                        "rename" => {
                            if let Some(value) = value {
                                name = value;
                            }
                        }
                        "default" => required = false,
                        "flatten" => flatten = true,
                        "skip" => skip = true,
                        _ => (),
                    })?;
                    if skip {
                        continue;
                    }
                    let ty = self.ty(&field.ty, scope, depth + 1)?;
                    required &= !nullable(&ty);
                    if flatten {
                        if ty["type"] != "map" {
                            return Err("flattened records require a source contract".into());
                        }
                        if additional.is_some() {
                            return Err("multiple flattened maps require a source contract".into());
                        }
                        additional = Some(ty["values"].clone());
                        continue;
                    }
                    if result.contains_key(&name) {
                        return Err(format!("duplicate Rust wire field {name}"));
                    }
                    result.insert(name, json!({"ty": ty, "required": required}));
                }
                let mut ty = json!({"type": "struct", "fields": result});
                if let Some(additional) = additional {
                    ty["additional"] = additional;
                }
                Ok(ty)
            }
            Item::Enum(value) => {
                let mut rename_all = None;
                serde_options(&value.attrs, |key, value| {
                    if key == "rename_all" {
                        rename_all = value;
                    }
                })?;
                let mut variants = Vec::new();
                for variant in &value.variants {
                    if !matches!(variant.fields, Fields::Unit) {
                        return Err("data-carrying enums require a source contract".into());
                    }
                    let mut skip = false;
                    serde_options(&variant.attrs, |key, _| {
                        if key == "skip" {
                            skip = true;
                        }
                    })?;
                    if skip {
                        continue;
                    }
                    let mut name = variant.ident.unraw().to_string();
                    if let Some(rule) = &rename_all {
                        name = rename(&name, rule)?;
                    }
                    serde_options(&variant.attrs, |key, value| {
                        if key == "rename"
                            && let Some(value) = value
                        {
                            name = value;
                        }
                    })?;
                    variants.push(name);
                }
                Ok(json!({"type": "enum", "values": variants}))
            }
            _ => Err(format!("{name} is not a supported Rust record")),
        }
    }
}

fn qualify(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.into()
    } else {
        format!("{module}::{name}")
    }
}
fn nullable(ty: &Value) -> bool {
    ty["type"] == "union"
        && ty["variants"]
            .as_array()
            .is_some_and(|variants| variants.iter().any(|variant| variant["type"] == "null"))
}
fn docs(attrs: &[syn::Attribute]) -> String {
    attrs
        .iter()
        .filter_map(|attr| {
            if let syn::Meta::NameValue(value) = &attr.meta
                && value.path.is_ident("doc")
                && let syn::Expr::Lit(literal) = &value.value
                && let syn::Lit::Str(text) = &literal.lit
            {
                return Some(text.value().trim().to_owned());
            }
            None
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn serde_options(
    attrs: &[syn::Attribute],
    mut apply: impl FnMut(&str, Option<String>),
) -> Result<(), String> {
    for attr in attrs.iter().filter(|attr| attr.path().is_ident("serde")) {
        attr.parse_nested_meta(|meta| {
            let key = meta
                .path
                .get_ident()
                .map(ToString::to_string)
                .unwrap_or_default();
            let value = if meta.input.peek(syn::Token![=]) {
                Some(meta.value()?.parse::<syn::LitStr>()?.value())
            } else {
                None
            };
            if key == "default" && value.is_some() {
                return Err(meta.error("computed defaults require a source contract"));
            }
            if ![
                "rename",
                "rename_all",
                "default",
                "flatten",
                "skip",
                "skip_serializing_if",
                "deny_unknown_fields",
            ]
            .contains(&key.as_str())
            {
                return Err(meta.error("custom serialization requires a source contract"));
            }
            apply(&key, value);
            Ok(())
        })
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}
fn rename(value: &str, rule: &str) -> Result<String, String> {
    let snake = value
        .char_indices()
        .flat_map(|(index, character)| {
            if character.is_uppercase() && index > 0 {
                vec!['_', character.to_ascii_lowercase()]
            } else {
                vec![character.to_ascii_lowercase()]
            }
        })
        .collect::<String>();
    Ok(match rule {
        "snake_case" => snake,
        "SCREAMING_SNAKE_CASE" => snake.to_uppercase(),
        "kebab-case" => snake.replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => snake.to_uppercase().replace('_', "-"),
        "lowercase" => value.to_lowercase(),
        "UPPERCASE" => value.to_uppercase(),
        "PascalCase" => value.into(),
        "camelCase" => value
            .chars()
            .enumerate()
            .map(|(i, c)| if i == 0 { c.to_ascii_lowercase() } else { c })
            .collect(),
        _ => return Err(format!("unsupported serde rename rule {rule}")),
    })
}

fn rename_field(value: &str, rule: &str) -> Result<String, String> {
    let pascal: String = value
        .split('_')
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                .unwrap_or_default()
        })
        .collect();
    Ok(match rule {
        "lowercase" | "snake_case" => value.into(),
        "UPPERCASE" | "SCREAMING_SNAKE_CASE" => value.to_ascii_uppercase(),
        "PascalCase" => pascal,
        "camelCase" => pascal
            .chars()
            .enumerate()
            .map(|(i, c)| if i == 0 { c.to_ascii_lowercase() } else { c })
            .collect(),
        "kebab-case" => value.replace('_', "-"),
        "SCREAMING-KEBAB-CASE" => value.to_ascii_uppercase().replace('_', "-"),
        _ => return Err(format!("unsupported serde rename rule {rule}")),
    })
}
