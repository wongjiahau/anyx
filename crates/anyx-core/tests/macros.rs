//! Macros: a call whose name holds a keyword is rewritten into its macro's
//! template before it is checked.

use anyx_core::files;

const UNLESS: &str = "
MACRO (UNLESS (condition) THEN (yes) ELSE (no)) IS ⁽QUOTE (
  MATCH (UNQUOTE (condition)) WITH [
    WHEN false THEN ⁽UNQUOTE (yes),
    WHEN true THEN ⁽UNQUOTE (no),
  ]
),
FUNCTION (n: Natural) is zero : Boolean IS ⁽MATCH n WITH [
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
         FUNCTION describe (n: Natural) : Natural IS
           ⁽IF (n) is zero THEN 100 ELSE ⁽UNLESS (n) is zero THEN n ELSE 0,"
    ))
    .unwrap();
}

#[test]
fn an_error_in_an_expansion_points_at_the_use() {
    // The condition isn't a `Boolean`; the error is at the use, line 13.
    let error = check(&format!(
        "{UNLESS}
FUNCTION wrong (n: Natural) : Natural IS ⁽IF n THEN 1 ELSE 2,"
    ))
    .unwrap_err();
    assert!(error.starts_with("main.anyx:13:"), "{error}");
}

#[test]
fn a_call_whose_name_holds_a_keyword_needs_a_macro() {
    let error = check("FUNCTION f : Natural IS ⁽NEVER 1 THEN 2,").unwrap_err();
    assert!(
        error.contains("no macro is called `NEVER _ THEN _`"),
        "{error}"
    );
}

#[test]
fn unquote_goes_only_in_a_template() {
    let error = check("FUNCTION f (n: Natural) : Natural IS ⁽UNQUOTE (n),").unwrap_err();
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
         FUNCTION f : Natural IS ⁽FOREVER 1,",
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
         FUNCTION f (n: Natural) : Natural IS ⁽UNLESS (n) is zero THEN 1 ELSE 2,",
    )
    .unwrap();
    let error = load(
        "USE \"private.anyx\",
         FUNCTION f (n: Natural) : Natural IS ⁽UNLESS (n) is zero THEN 1 ELSE 2,",
    )
    .unwrap_err();
    assert!(error.contains("without `PUBLIC`"), "{error}");
}
