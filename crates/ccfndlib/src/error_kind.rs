use crate::Error;

impl Error {
    pub fn kind(&self) -> &'static str {
        match self {
            Error::Invalid => "invalid",
            Error::NotFound => "not_found",
            Error::Conflict | Error::IllegalTransition => "conflict",
            Error::Storage => "storage",
        }
    }
}
