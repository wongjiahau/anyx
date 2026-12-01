//! Ascription: `(red : Colour)` is `red`, checked against `Colour`.

use anyx_core::{
    kernel::{Document, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

fn check(source: &str) -> Result<(), String> {
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let lowered = lower_document(&parsed.document.map_err(|error| error.render(source, "x"))?)
        .map_err(|error| error.message)?;
    TypeChecker::default()
        .check_document(&Document::try_from(&lowered).unwrap())
        .map(|_| ())
        .map_err(|error| error.to_string())
}

const COLOURS: &str = "
    DATA Colour WITH [red, green],
    DATA Light WITH [amber],
    FUNCTION paint (colour AS Colour) AS Colour IS colour,";

#[test]
fn an_ascription_has_the_type_it_names() {
    assert_eq!(
        check(&format!(
            "{COLOURS} FUNCTION c AS Colour IS (red AS Colour),
             FUNCTION p AS Colour IS paint (green AS Colour),"
        )),
        Ok(())
    );
}

#[test]
fn an_ascription_must_fit_what_it_ascribes() {
    assert!(check(&format!("{COLOURS} FUNCTION c AS Light IS (red AS Light),")).is_err());
    assert!(
        check(&format!(
            "{COLOURS} FUNCTION c AS Light IS (red AS Colour),"
        ))
        .is_err()
    );
}

#[test]
fn what_an_ascription_names_must_be_a_type() {
    assert!(
        check(&format!(
            "{COLOURS} FUNCTION c AS Colour IS (red AS green),"
        ))
        .is_err()
    );
}

#[test]
fn a_parameter_before_an_arrow_is_still_a_function_type() {
    assert_eq!(
        check(
            "FUNCTION (m AS Natural) plus (n AS Natural) AS Natural IS m,
             FUNCTION add AS ((m AS Natural) TO ⁽(n AS Natural) TO Natural) IS (_ plus _),"
        ),
        Ok(())
    );
}

#[test]
fn symbol_words_the_core_used_are_free_for_a_file_to_declare() {
    // The core writes `AS` and `TO`, so `:` and `->` are a file's to name.
    let source = "
DATA Pair WITH [(first AS Natural) : (second AS Natural)],
FUNCTION (from AS Natural) -> (to AS Natural) AS Pair IS (from) : (to),
FUNCTION step AS Pair IS (1) -> (2),
";
    anyx_core::files::single("main.anyx", source)
        .and_then(|files| files.check().map(|_| ()))
        .unwrap_or_else(|error| panic!("{}", error.message));
}
