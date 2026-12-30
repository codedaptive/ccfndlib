use crate::Command;
use ccfndlib::{Error, FileInput};
use serde::{de::DeserializeOwned, Deserialize};
use std::path::PathBuf;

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GuidanceRequest {
    directory: PathBuf,
    severity: u8,
}

fn decode<T: DeserializeOwned>(input: &[u8]) -> Result<T, Error> {
    serde_json::from_slice(input).map_err(|_| Error::Invalid)
}

fn decode_file(input: &[u8]) -> Result<FileInput, Error> {
    let file = decode::<FileInput>(input)?;
    if file.obligation.is_some() && !decode::<FileShape>(input)?.obligation.is_object() {
        return Err(Error::Invalid);
    }
    Ok(file)
}

pub(crate) fn parse_request(verb: &str, input: &[u8]) -> Result<Command, Error> {
    if !input.trim_ascii_start().starts_with(b"{") {
        return Err(Error::Invalid);
    }
    match verb {
        "file" => decode_file(input).map(Command::File),
        "get" => Ok(Command::Get(decode::<GetRequest>(input)?.id)),
        "tally" => decode::<TallyRequest>(input).map(|_| Command::Tally),
        "decide" => decode(input).map(Command::Decide),
        "guidance" => {
            let GuidanceRequest { directory, severity } = decode(input)?;
            Ok(Command::Guidance { directory, severity })
        }
        _ => Err(Error::Invalid),
    }
}
