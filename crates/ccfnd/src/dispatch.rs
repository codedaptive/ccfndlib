use crate::{parse_request::parse_request, Command};
use ccfndlib::{Error, Store};
use serde_json::{json, to_vec};
use std::env;
use std::ffi::OsStr;
use std::io::{self, Read, Write};
use std::process::ExitCode;

pub fn run() -> ExitCode {
    match execute() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{}", json!({"error": error.kind()}));
            ExitCode::FAILURE
        }
    }
}

fn execute() -> Result<(), Error> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [flag, path, verb] = args.as_slice() else {
        return Err(Error::Invalid);
    };
    if flag != "--db" || path.is_empty() {
        return Err(Error::Invalid);
    }
    let Some(verb @ ("file" | "get" | "tally")) = verb.to_str() else {
        return Err(Error::Invalid);
    };
    let mut input = Vec::new();
    io::stdin()
        .lock()
        .read_to_end(&mut input)
        .map_err(|_| Error::Invalid)?;
    let mut output = dispatch(path, parse_request(verb, &input)?)?;
    output.push(b'\n');
    io::stdout()
        .lock()
        .write_all(&output)
        .map_err(|_| Error::Storage)
}

fn dispatch(path: &OsStr, command: Command) -> Result<Vec<u8>, Error> {
    let store = Store::open(path)?;
    match command {
        Command::File(input) => to_vec(&store.file(input)?),
        Command::Get(id) => to_vec(&store.get(&id)?),
        Command::Tally => to_vec(&store.tally()?),
    }
    .map_err(|_| Error::Storage)
}
