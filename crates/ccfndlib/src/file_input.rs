use crate::Obligation;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileInput {
    pub source: String,
    pub revision: String,
    pub path: String,
    pub line: Option<u64>,
    pub by: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    pub category: String,
    pub severity: u8,
    pub evidence: String,
    pub dedupe_key: Option<String>,
    #[serde(default)]
    pub links: Vec<String>,
    pub obligation: Option<Obligation>,
}
