use serde::Serialize;

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Tally {
    pub observations: u64,
    pub obligations: u64,
}
