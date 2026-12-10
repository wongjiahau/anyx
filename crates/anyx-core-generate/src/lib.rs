//! Generates a Rust server and a TypeScript client from a schema written in
//! the anyx core.
//!
//! - A `DATA` becomes a type in both, sent as JSON with its constructor's
//!   name under `kind`. A `RECORD` is sent as its fields alone.
//! - A `FUNCTION` without a body is served: a method of the Rust `Server`
//!   trait.
//! - A `FUNCTION` with a body is compiled to Rust as written.
//! - A bodied function with a parameter of an indexed family is an entry
//!   point: the client calls it, one method per constructor, and the server
//!   checks each argument against the type that constructor fixes before
//!   running it.
//!
//! See [`model`] for how types and functions are read.

pub mod client;
mod json;
pub mod model;
mod names;
mod rust;
mod typescript;

use anyx_core::files;
use std::fmt;

pub use model::Schema;
pub use names::{camel_case, field_name, pascal_case, snake_case};
pub use rust::{rust, rust_config};
pub use typescript::typescript;

/// Why a schema has no generated code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub message: String,
}

impl Error {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

/// Parse, check and read a schema of one file. `file` names it in errors.
pub fn load(source: &str, file: &str) -> Result<Schema, Error> {
    build(&files::single(file, source).map_err(|error| Error::new(error.message))?)
}

/// Parse, check and read a schema whose entry is `entry`, reading each file
/// it uses with `read`.
pub fn load_files<E: fmt::Display>(
    entry: &str,
    read: impl FnMut(&str) -> Result<String, E>,
) -> Result<Schema, Error> {
    build(&files::load(entry, read).map_err(|error| Error::new(error.message))?)
}

/// Read a schema already parsed, as a config reader has it.
pub fn from_files(files: &files::Files) -> Result<Schema, Error> {
    build(files)
}

pub(crate) fn build(files: &files::Files) -> Result<Schema, Error> {
    let checked = files.check().map_err(|error| Error::new(error.message))?;
    model::build(checked.checker, &checked.document, &checked.lowered)
}
