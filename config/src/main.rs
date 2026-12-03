//! `anyx-config SCHEMA [FILE]`: checks FILE against SCHEMA, or, without
//! FILE, checks SCHEMA against the meta-schema.

use std::process::ExitCode;

use anyx_config::{Problem, Schema};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (schema_path, file_path) = match arguments.as_slice() {
        [schema] => (schema, None),
        [schema, file] => (schema, Some(file)),
        _ => {
            eprintln!("usage: anyx-config SCHEMA [FILE]");
            return ExitCode::from(2);
        }
    };
    let read =
        |path: &String| std::fs::read_to_string(path).map_err(|error| eprintln!("{path}: {error}"));
    let Ok(schema_source) = read(schema_path) else {
        return ExitCode::from(2);
    };
    let report = |path: &str, source: &str, problems: &[Problem]| {
        for problem in problems {
            eprintln!("{}", problem.render(path, source));
        }
    };
    let schema = match Schema::parse(&schema_source) {
        Ok(schema) => schema,
        Err(problems) => {
            report(schema_path, &schema_source, &problems);
            return ExitCode::FAILURE;
        }
    };
    let Some(file_path) = file_path else {
        return ExitCode::SUCCESS;
    };
    let Ok(source) = read(file_path) else {
        return ExitCode::from(2);
    };
    let problems = schema.check(&source);
    report(file_path, &source, &problems);
    if problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
