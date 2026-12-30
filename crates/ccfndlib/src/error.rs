#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    Invalid,
    NotFound,
    Conflict,
    IllegalTransition,
    Storage,
}
