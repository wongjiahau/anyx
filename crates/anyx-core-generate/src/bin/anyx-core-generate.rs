//! `anyx-core-generate SCHEMA (--rust | --typescript | --rust-config)`:
//! print the generated Rust module or TypeScript client of a core schema,
//! or the Rust module that reads a config file of it.

use std::process::ExitCode;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [path, target] = arguments.as_slice() else {
        eprintln!("Usage: anyx-core-generate SCHEMA (--rust | --typescript | --rust-config)");
        return ExitCode::FAILURE;
    };
    // Each file read, to embed in a config reader.
    let mut files = Vec::new();
    let read = |path: &str| {
        let text = std::fs::read_to_string(path)?;
        files.push((path.to_owned(), text.clone()));
        Ok::<_, std::io::Error>(text)
    };
    let result = anyx_core_generate::load_files(path, read)
        .map_err(|error| error.message)
        .and_then(|schema| {
            match target.as_str() {
                "--rust" => anyx_core_generate::rust(&schema),
                "--typescript" => anyx_core_generate::typescript(&schema),
                "--rust-config" => anyx_core_generate::rust_config(&schema, path, &files),
                _ => return Err(format!("unknown target `{target}`")),
            }
            .map_err(|error| error.message)
        });
    match result {
        Ok(code) => {
            print!("{code}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
