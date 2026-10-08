/// A new API key. Show `secret` to the caller once and store `key_hash`.
pub struct NewApiKey {
    pub prefix: String,
    pub secret: String,
    pub key_hash: String,
}
