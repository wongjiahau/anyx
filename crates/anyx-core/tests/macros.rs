//! Macros: a call whose name holds a keyword is rewritten into its macro's
//! template when it is lowered, hygienically.

use anyx_core::{files, kernel::Term, parser, parser::support};

const UNLESS: &str = "
MACRO (UNLESS (condition) THEN (yes) ELSE (no)) IS ⁽QUOTE (
  MATCH (UNQUOTE (condition)) WITH [
    WHEN false THEN ⁽UNQUOTE (yes),
    WHEN true THEN ⁽UNQUOTE (no),
  ]
),
FUNCTION (n AS Natural) is zero AS Boolean IS ⁽MATCH n WITH [
  WHEN zero THEN true,
  WHEN successor of (k) THEN false,
],
";

fn check(source: &str) -> Result<(), String> {
    files::single("main.anyx", source)
        .and_then(|files| files.check().map(|_| ()))
        .map_err(|error| error.message)
}

#[test]
fn a_macro_use_is_its_template_with_the_arguments_in_place() {
    // `IF` is the prelude's.
    check(&format!(
        "{UNLESS}
         FUNCTION describe (n AS Natural) AS Natural IS
           ⁽IF (n) is zero THEN 100 ELSE ⁽UNLESS (n) is zero THEN n ELSE 0,"
    ))
    .unwrap();
}

#[test]
fn an_error_in_an_expansion_points_at_the_use() {
    // The condition isn't a `Boolean`; the error is at the use, line 13.
    let error = check(&format!(
        "{UNLESS}
FUNCTION wrong (n AS Natural) AS Natural IS ⁽IF n THEN 1 ELSE 2,"
    ))
    .unwrap_err();
    assert!(error.starts_with("main.anyx:13:"), "{error}");
}

#[test]
fn a_call_whose_name_holds_a_keyword_needs_a_macro() {
    let error = check("FUNCTION f AS Natural IS ⁽NEVER 1 THEN 2,").unwrap_err();
    assert!(
        error.contains("no macro is called `NEVER _ THEN _`"),
        "{error}"
    );
}

#[test]
fn unquote_goes_only_in_a_template() {
    let error = check("FUNCTION f (n AS Natural) AS Natural IS ⁽UNQUOTE (n),").unwrap_err();
    assert!(error.contains("only in a macro's template"), "{error}");
}

#[test]
fn a_template_unquotes_only_its_parameters() {
    let error = check("MACRO (TWICE (x)) IS ⁽QUOTE (UNQUOTE (y)),").unwrap_err();
    assert!(error.contains("has no parameter `y`"), "{error}");
}

#[test]
fn a_macro_may_not_use_itself() {
    let error = check(
        "MACRO (FOREVER (x)) IS ⁽QUOTE (FOREVER (UNQUOTE (x))),
         FUNCTION f AS Natural IS ⁽FOREVER 1,",
    )
    .unwrap_err();
    assert!(error.contains("uses itself"), "{error}");
}

#[test]
fn a_macro_is_named_like_a_function_across_files() {
    let load = |main: &str| {
        files::load("main.anyx", |path: &str| match path {
            "main.anyx" => Ok(main.to_owned()),
            "unless.anyx" => Ok(UNLESS
                .replace("MACRO", "PUBLIC MACRO")
                .replace("FUNCTION", "PUBLIC FUNCTION")),
            "private.anyx" => Ok(UNLESS.replace("FUNCTION", "PUBLIC FUNCTION")),
            _ => Err(format!("no file `{path}`")),
        })
        .and_then(|files| files.check().map(|_| ()))
        .map_err(|error| error.message)
    };
    load(
        "USE \"unless.anyx\",
         FUNCTION f (n AS Natural) AS Natural IS ⁽UNLESS (n) is zero THEN 1 ELSE 2,",
    )
    .unwrap();
    let error = load(
        "USE \"private.anyx\",
         FUNCTION f (n AS Natural) AS Natural IS ⁽UNLESS (n) is zero THEN 1 ELSE 2,",
    )
    .unwrap_err();
    assert!(error.contains("without `PUBLIC`"), "{error}");
}

/// `expression`, in the last of the files `read` gives, evaluated.
fn evaluate(read: impl Fn(&str) -> Result<String, String>, expression: &str) -> Term {
    let files = files::load("main.anyx", |path: &str| read(path))
        .unwrap_or_else(|error| panic!("{}", error.message));
    let checker = files
        .check()
        .unwrap_or_else(|error| panic!("{}", error.message))
        .checker;
    let parsed = support::parse(expression, |nodes| {
        let mut expressions = support::document(nodes);
        let expression = expressions.one(parser::decode_expression, "an expression")?;
        expressions.finish()?;
        Ok(expression)
    });
    let expression = parsed.document.unwrap_or_else(|_| panic!("{expression}"));
    let lowered = files
        .lower_expression(&expression)
        .unwrap_or_else(|error| panic!("{}", error.message));
    let term = Term::try_from(&lowered).unwrap();
    checker.normalize(&term).unwrap()
}

fn one_file(source: &str) -> impl Fn(&str) -> Result<String, String> + '_ {
    move |path| match path {
        "main.anyx" => Ok(source.to_owned()),
        _ => Err(format!("no file `{path}`")),
    }
}

#[test]
fn a_name_the_template_binds_does_not_capture_one_in_an_argument() {
    // The template binds `first` around the argument `value`; the use
    // passes its own `first` there. Captured, `pick 7 3` would be 2.
    let source = "
MACRO (UNLESS ZERO (n) THEN (value)) IS ⁽QUOTE (
  MATCH (UNQUOTE (n)) WITH [
    WHEN zero THEN zero,
    WHEN successor of (first) THEN ⁽UNQUOTE (value),
  ]
),
FUNCTION pick (first AS Natural) (second AS Natural) AS Natural IS ⁽UNLESS ZERO (second) THEN first,
";
    assert_eq!(
        evaluate(one_file(source), "pick 7 3"),
        evaluate(one_file(source), "7")
    );
}

#[test]
fn a_name_at_the_use_does_not_capture_one_in_the_template() {
    // The template means the function `ten`; the use has a local `ten`.
    let source = "
FUNCTION ten AS Natural IS 10,
FUNCTION (a AS Natural) plus (b AS Natural) AS Natural IS ⁽MATCH a WITH [
  WHEN zero THEN b,
  WHEN successor of (k) THEN successor of ((k) plus (b)),
],
MACRO (TEN MORE THAN (n)) IS ⁽QUOTE ((UNQUOTE (n)) plus (ten)),
FUNCTION more (ten AS Natural) AS Natural IS ⁽TEN MORE THAN (ten),
";
    assert_eq!(
        evaluate(one_file(source), "more 1"),
        evaluate(one_file(source), "11")
    );
}

#[test]
fn a_template_names_what_the_file_declaring_the_macro_names() {
    // `ten` isn't `PUBLIC`, yet the template, read in `ten.anyx`, names it.
    let read = |path: &str| match path {
        "main.anyx" => Ok("USE \"ten.anyx\",
FUNCTION eleven AS Natural IS ⁽TEN AFTER (1),"
            .to_owned()),
        "ten.anyx" => Ok("
FUNCTION ten AS Natural IS 10,
FUNCTION (a AS Natural) plus (b AS Natural) AS Natural IS ⁽MATCH a WITH [
  WHEN zero THEN b,
  WHEN successor of (k) THEN successor of ((k) plus (b)),
],
PUBLIC MACRO (TEN AFTER (n)) IS ⁽QUOTE ((UNQUOTE (n)) plus (ten)),
"
        .to_owned()),
        _ => Err(format!("no file `{path}`")),
    };
    assert_eq!(evaluate(read, "eleven"), evaluate(one_file(""), "11"));
}
