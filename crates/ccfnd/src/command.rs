use ccfndlib::{Decision, FileInput};
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    File(FileInput),
    Get(String),
    Tally,
    Decide(Decision),
    Guidance { directory: PathBuf, severity: u8 },
}
