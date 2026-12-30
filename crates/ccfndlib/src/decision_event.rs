use crate::Decision;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecisionEvent {
    #[serde(flatten)]
    pub decision: Decision,
    pub time: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub successor_id: Option<String>,
}
