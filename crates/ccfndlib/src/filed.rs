use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Filed {
    pub id: String,
    pub created: bool,
}
