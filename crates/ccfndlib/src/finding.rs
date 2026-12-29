use crate::FileInput;
use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub id: String,
    #[serde(flatten)]
    pub input: FileInput,
    pub status: String,
}
