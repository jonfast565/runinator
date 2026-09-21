#[allow(unused_imports)]
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EffectChunk {
    pub stream: String,
    pub content: String,
}

impl From<ProviderExecutionEvent> for Option<EffectChunk> {
    fn from(event: ProviderExecutionEvent) -> Self {
        match event {
            ProviderExecutionEvent::Chunk { stream, content } => {
                Some(EffectChunk { stream, content })
            }
            _ => None,
        }
    }
}
