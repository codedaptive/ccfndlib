use crate::{DecisionEvent, FileInput};
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub id: String,
    #[serde(flatten)]
    pub input: FileInput,
    pub status: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub history: Vec<DecisionEvent>,
}
