use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CredentialInjection {
    Parameter {
        name: String,
        #[serde(default = "default_secret_template")]
        template: String,
    },
    Environment {
        name: String,
        #[serde(default = "default_secret_template")]
        template: String,
    },
    Arguments {
        values: Vec<String>,
    },
    Header {
        name: String,
        #[serde(default = "default_secret_template")]
        template: String,
    },
}
