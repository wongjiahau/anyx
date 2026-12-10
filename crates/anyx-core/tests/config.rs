//! The config example in `core/README.md` type-checks, and a job that
//! writes only its schedule gets the defaults.

use anyx_core::{
    files,
    kernel::{Global, Term},
    lowering::GlobalKind,
};

const JOBS: &str = include_str!("fixtures/jobs.anyx");

#[test]
fn the_readme_config_checks() {
    files::single("jobs.anyx", JOBS)
        .and_then(|files| files.check().map(|_| ()))
        .map_err(|error| error.message)
        .unwrap();
}

#[test]
fn a_duration_is_its_milliseconds() {
    let files = files::single(
        "time.anyx",
        "FUNCTION a : Duration = duration { 1 hours, 30 seconds },
         FUNCTION b : Duration = { 3630000 milliseconds },
         FUNCTION c : Natural = (2 * 3₎ + 4),",
    )
    .unwrap();
    let checked = files.check().map_err(|error| error.message).unwrap();
    let normal = |name: &str| {
        checked
            .checker
            .normalize(&Term::Global(Global {
                name: name.into(),
                kind: GlobalKind::Function,
            }))
            .unwrap()
    };
    assert_eq!(normal("a"), normal("b"));
    assert_eq!(normal("c"), Term::Natural(10));
}
