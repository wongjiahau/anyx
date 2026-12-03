//! `anyx-config SCHEMA [FILE]`: checks FILE as a value of SCHEMA's `ROOT`,
//! or, without FILE, checks SCHEMA alone.

use std::process::ExitCode;

use anyx_config::Schema;

fn main() -> ExitCode {
    // The evaluator recurses once per list cell, and once per unit of a
    // number it counts down.
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(run)
        .expect("a thread to check on")
        .join()
        .expect("checking not to panic")
}

fn run() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (schema_path, file_path) = match arguments.as_slice() {
        [schema] => (schema, None),
        [schema, file] => (schema, Some(file)),
        _ => {
            eprintln!("usage: anyx-config SCHEMA [FILE]");
            return ExitCode::from(2);
        }
    };
    let schema = match Schema::load(schema_path, |path: &str| std::fs::read_to_string(path)) {
        Ok(schema) => schema,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    let Some(file_path) = file_path else {
        return ExitCode::SUCCESS;
    };
    let source = match std::fs::read_to_string(file_path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("{file_path}: {error}");
            return ExitCode::from(2);
        }
    };
    let problems = schema.check(&source);
    for problem in &problems {
        eprintln!("{}", problem.render(file_path, &source));
    }
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
