use anyx_core::files;
use anyx_core_assemble::{Platform, assemble, file};
use std::{env, fs, process::ExitCode};

const USAGE: &str = "Usage: anyx-core-assemble FILE [--linux]

Writes each `Function of (count) words` in FILE, and in the files it uses, as
AArch64 assembly, for macOS on Apple silicon unless `--linux` is given.";

fn main() -> ExitCode {
    let arguments: Vec<_> = env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["--help"] => Ok(format!("{USAGE}\n")),
        [path] => run(path, Platform::MacOs),
        [path, "--linux"] => run(path, Platform::Linux),
        _ => Err(USAGE.to_owned()),
    };
    match result {
        Ok(text) => {
            print!("{text}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &str, platform: Platform) -> Result<String, String> {
    let files =
        files::load(path, |path: &str| fs::read_to_string(path)).map_err(|error| error.message)?;
    let checked = files.check().map_err(|error| error.message)?;
    let functions = assemble(&files, &checked, platform)?;
    if functions.is_empty() {
        return Err(format!("{path}: no `Function of (count) words` to write"));
    }
    Ok(file(&functions, platform))
}
