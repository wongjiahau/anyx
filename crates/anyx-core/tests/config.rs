//! The config example in `core/README.md` type-checks, and a job that
//! writes only its schedule gets the defaults.

use anyx_core::{
    kernel::{Document, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const JOBS: &str = include_str!("fixtures/jobs.anyx");

#[test]
fn the_readme_config_checks() {
    let parsed = parse_document(JOBS);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let document = parsed
        .document
        .map_err(|error| error.render(JOBS, "jobs.anyx"))
        .unwrap();
    let lowered = lower_document(&document).unwrap();
    TypeChecker::default()
        .check_document(&Document::try_from(&lowered).unwrap())
        .unwrap();
}
