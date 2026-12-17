//! Syntax, name resolution and term representation for the dependently typed anyx core.

mod diagnostics;
pub mod files;
pub mod kernel;
pub mod lowering;
mod macros;
// Regenerate from the workspace root with:
// cargo run -p anyx-generator --bin anyx-generate -- core/core.grammar.anyx > crates/anyx-core/src/parser.rs
#[allow(clippy::large_enum_variant)]
pub mod parser;
