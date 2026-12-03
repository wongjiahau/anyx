//! A document over several files: `USE "path"` loads a file, and a file
//! names only what it declares, the `PUBLIC` declarations of the files it
//! uses itself, and the prelude.

use anyx_core::files::{self, Files};
use std::collections::HashMap;

fn load(files: &[(&str, &str)]) -> Result<Files, String> {
    let files: HashMap<_, _> = files.iter().copied().collect();
    files::load("main.anyx", |path: &str| {
        files
            .get(path)
            .map(|text| (*text).to_owned())
            .ok_or("no such file")
    })
    .map_err(|error| error.message)
}

fn check(files: &[(&str, &str)]) -> Result<(), String> {
    load(files)?
        .check()
        .map(|_| ())
        .map_err(|error| error.message)
}

const COLOURS: (&str, &str) = (
    "colours.anyx",
    "PUBLIC DATA Colour WITH [red, green],
     DATA Secret WITH [hidden],",
);

#[test]
fn a_file_names_what_a_file_it_uses_declares_public() {
    assert_eq!(
        check(&[
            COLOURS,
            (
                "main.anyx",
                r#"USE "colours.anyx", FUNCTION c AS Colour IS red,"#
            ),
        ]),
        Ok(())
    );
}

#[test]
fn a_declaration_without_public_stays_in_its_file() {
    let error = check(&[
        COLOURS,
        (
            "main.anyx",
            r#"USE "colours.anyx", FUNCTION s AS Secret IS hidden,"#,
        ),
    ])
    .unwrap_err();
    assert_eq!(
        error,
        "main.anyx:1:35: `Secret` is declared in `colours.anyx` without `PUBLIC`, so only that file names it"
    );
}

#[test]
fn a_file_loaded_through_another_is_not_named() {
    let files = [
        COLOURS,
        (
            "paint.anyx",
            r#"USE "colours.anyx",
               PUBLIC DATA Paint WITH [paint (colour AS Colour)],
               PUBLIC FUNCTION favourite AS Paint IS paint (red),"#,
        ),
    ];
    // The type of `favourite` mentions `Colour`, which is loaded, so checking
    // works without `main.anyx` naming it.
    let main = (
        "main.anyx",
        r#"USE "paint.anyx", FUNCTION p AS Paint IS favourite,"#,
    );
    assert_eq!(check(&[files[0], files[1], main]), Ok(()));
    let error = check(&[
        files[0],
        files[1],
        (
            "main.anyx",
            r#"USE "paint.anyx", FUNCTION c AS Colour IS red,"#,
        ),
    ])
    .unwrap_err();
    assert!(
        error.contains("`Colour` is declared in `colours.anyx`, which this file doesn't `USE`"),
        "{error}"
    );
}

#[test]
fn uses_may_not_go_round() {
    let error = check(&[
        ("main.anyx", r#"USE "a.anyx","#),
        ("a.anyx", r#"USE "b/../main.anyx","#),
    ])
    .unwrap_err();
    assert!(
        error.contains("makes a cycle: main.anyx → a.anyx → main.anyx"),
        "{error}"
    );
}

#[test]
fn a_path_is_relative_to_the_file_that_writes_it() {
    assert_eq!(
        check(&[
            (
                "main.anyx",
                r#"USE "shapes/shape.anyx", FUNCTION s AS Shape IS circle,"#
            ),
            (
                "shapes/shape.anyx",
                r#"USE "../colours.anyx", PUBLIC DATA Shape WITH [circle],"#
            ),
            COLOURS,
        ]),
        Ok(())
    );
    let error = check(&[("main.anyx", r#"USE "missing.anyx","#)]).unwrap_err();
    assert_eq!(
        error,
        "main.anyx:1:1: can't read `missing.anyx`: no such file"
    );
}

#[test]
fn overloads_may_come_from_different_files() {
    assert_eq!(
        check(&[
            COLOURS,
            ("lights.anyx", "PUBLIC DATA Light WITH [red, amber],"),
            (
                "main.anyx",
                r#"USE "colours.anyx", USE "lights.anyx",
                   FUNCTION c AS Colour IS red,
                   FUNCTION l AS Light IS red,"#
            ),
        ]),
        Ok(())
    );
}

#[test]
fn an_error_names_the_file_it_is_in() {
    let error = check(&[
        (
            "colours.anyx",
            "PUBLIC DATA Colour WITH [red],
             PUBLIC FUNCTION wrong AS Colour IS 3,",
        ),
        ("main.anyx", r#"USE "colours.anyx","#),
    ])
    .unwrap_err();
    assert!(error.starts_with("colours.anyx:2:"), "{error}");
}

#[test]
fn every_file_uses_the_prelude() {
    assert_eq!(
        check(&[(
            "main.anyx",
            "FUNCTION yes AS Boolean IS true,
             FUNCTION none AS Optional (Natural) IS nothing of (Natural),"
        )]),
        Ok(())
    );
    let error = check(&[("main.anyx", "DATA Duration WITH [yes, no],")]).unwrap_err();
    assert!(
        error.contains("duplicate declaration of `Duration`, which `prelude.anyx` declares"),
        "{error}"
    );
}
