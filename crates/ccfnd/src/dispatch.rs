use crate::{execute::execute, parse_request::parse_request};
use ccfndlib::Error;
use serde_json::json;
use std::env;
use std::io::{self, Read, Write};
use std::process::ExitCode;

pub fn run() -> ExitCode {
    match dispatch() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "{}", json!({"error": error.kind()}));
            match error {
                Error::IllegalTransition => ExitCode::from(2),
                _ => ExitCode::FAILURE,
            }
        }
    }
}

fn dispatch() -> Result<(), Error> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let (path, verb) = match args.as_slice() {
        [verb] if verb == "guidance" => (None, "guidance"),
        [flag, path, verb] if flag == "--db" => {
            let Some(verb @ ("file" | "get" | "tally" | "decide")) = verb.to_str() else {
                return Err(Error::Invalid);
            };
            (Some(path.as_os_str()), verb)
        }
        _ => return Err(Error::Invalid),
    };
    let mut input = Vec::new();
    io::stdin()
        .lock()
        .read_to_end(&mut input)
        .map_err(|_| Error::Invalid)?;
    let mut output = execute(path, parse_request(verb, &input)?)?;
    output.push(b'\n');
    io::stdout()
        .lock()
        .write_all(&output)
        .map_err(|_| Error::Storage)
}
