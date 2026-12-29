use crate::Command;
use ccfndlib::{Error, FileInput};
use serde::{de::DeserializeOwned, Deserialize};

#[derive(Deserialize)]
struct FileShape {
    obligation: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GetRequest {
    id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TallyRequest {}

fn decode<T: DeserializeOwned>(input: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(input).map_err(|_| Error::Invalid)
}

pub(crate) fn parse_request(verb: &str, input: &[u8]) -> Result<Command, Error> {
    if !input.trim_ascii_start().starts_with(b"{") {
        return Err(Error::Invalid);
    }
    match verb {
        "file" => {
            let file = decode::<FileInput>(input)?;
            if file.obligation.is_some() && !decode::<FileShape>(input)?.obligation.is_object() {
                return Err(Error::Invalid);
            }
            Ok(Command::File(file))
        }
        "get" => Ok(Command::Get(decode::<GetRequest>(input)?.id)),
        "tally" => decode::<TallyRequest>(input).map(|_| Command::Tally),
        _ => Err(Error::Invalid),
    }
}
