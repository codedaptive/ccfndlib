use crate::Command;
use ccfndlib::{review_guidance, Error, Store};
use serde_json::{json, to_vec};
use std::ffi::OsStr;

pub(crate) fn execute(path: Option<&OsStr>, command: Command) -> Result<Vec<u8>, Error> {
    let store = || Store::open(path.ok_or(Error::Invalid)?);
    match command {
        Command::File(input) => to_vec(&store()?.file(input)?),
        Command::Get(id) => to_vec(&store()?.get(&id)?),
        Command::Tally => to_vec(&store()?.tally()?),
        Command::Decide(decision) => to_vec(&store()?.decide(decision)?),
        Command::Guidance { directory, severity } => to_vec(&json!({
            "human_review": review_guidance(&directory, severity)?
        })),
    }
    .map_err(|_| Error::Storage)
}
