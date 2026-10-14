use crate::{Context, InvocationRequest, ProviderError, Result};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs, io::Read, path::Path};
type Handler = Box<dyn Fn(Value, &Context) -> Result<Value>>;
/// Typed export registration and protocol dispatch.
#[derive(Default)]
pub struct Registry {
    actions: BTreeMap<String, Handler>,
}
impl Registry {
    pub fn register<I: DeserializeOwned + 'static, O: Serialize + 'static>(
        &mut self,
        name: &str,
        handler: impl Fn(I, &Context) -> Result<O> + 'static,
    ) -> Result<()> {
        if self.actions.contains_key(name) {
            return Err(ProviderError::invalid(format!("duplicate export {name}")));
        }
        self.actions.insert(
            name.into(),
            Box::new(move |input, context| {
                let input = serde_json::from_value(input)
                    .map_err(|error| ProviderError::invalid(error.to_string()))?;
                let result = handler(input, context)?;
                let output = serde_json::to_value(result).map_err(|error| {
                    ProviderError::new("FUNC007", "packages.invalid_output", error.to_string())
                })?;
                Ok(match output {
                    Value::Null => json!({}),
                    Value::Object(_) => output,
                    _ => json!({"result":output}),
                })
            }),
        );
        Ok(())
    }
    pub fn invoke(&self, name: &str, payload: Value) -> Result<Value> {
        if payload["protocol"] != 1 || payload["kind"] != "invoke" {
            return Err(ProviderError::invalid("unsupported invocation protocol"));
        }
        let handler = self
            .actions
            .get(name)
            .ok_or_else(|| ProviderError::invalid(format!("unknown export {name}")))?;
        let request: InvocationRequest =
            serde_json::from_value(payload["context"]["request"].clone())
                .map_err(|error| ProviderError::invalid(error.to_string()))?;
        handler(payload["input"].clone(), &Context::new(request))
    }
    pub fn run(&self) -> Result<()> {
        let output = std::env::var("RUNINATOR_OUTPUT").map_err(ProviderError::failed)?;
        let result = (|| {
            let input = std::env::var("RUNINATOR_INPUT").map_err(ProviderError::failed)?;
            let mut bytes = Vec::new();
            fs::File::open(input)
                .map_err(ProviderError::failed)?
                .take(8 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)
                .map_err(ProviderError::failed)?;
            if bytes.len() > 8 * 1024 * 1024 {
                return Err(ProviderError::invalid("input exceeded 8 MiB"));
            }
            let payload = serde_json::from_slice(&bytes)
                .map_err(|error| ProviderError::invalid(error.to_string()))?;
            let value = self.invoke(
                &std::env::var("RUNINATOR_HANDLER").map_err(ProviderError::failed)?,
                payload,
            )?;
            fs::write(
                &output,
                serde_json::to_vec(&value).map_err(ProviderError::failed)?,
            )
            .map_err(ProviderError::failed)
        })();
        if let Err(error) = &result {
            let target = Path::new(&output).with_file_name("error.json");
            let temporary = target.with_file_name("error.json.partial");
            let frame = json!({"protocol":1,"kind":"error","code":error.code,"key":error.key,"message":error.message.chars().take(8192).collect::<String>()});
            fs::write(&temporary, frame.to_string()).map_err(ProviderError::failed)?;
            fs::rename(temporary, target).map_err(ProviderError::failed)?;
        }
        result
    }
}
