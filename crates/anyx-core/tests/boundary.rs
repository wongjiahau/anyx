//! `SERVER` and `CALLABLE`: what the server provides, and what a client may
//! call, checked at the boundary between them.

use anyx_core::files;

fn check(source: &str) -> Result<(), String> {
    files::single("main.anyx", source)
        .and_then(|files| files.check().map(|_| ()))
        .map_err(|error| error.message)
}

#[test]
fn a_server_type_has_values_but_no_constructors() {
    check(
        "SERVER DATA Account,
         SERVER FUNCTION account from (token AS Text) AS Optional (Account),
         CALLABLE FUNCTION signed in (token AS Text) AS Boolean IS
           ⁽MATCH account from (token) WITH [
             WHEN nothing of (none) THEN false,
             WHEN something of (some) is (account) THEN true,
           ],",
    )
    .unwrap();
}

#[test]
fn a_server_type_cant_be_matched_on() {
    let error = check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone AS Account,
         FUNCTION anything AS Boolean IS ⁽MATCH anyone WITH [],",
    )
    .unwrap_err();
    assert!(error.contains("anything"), "{error}");
}

#[test]
fn a_server_function_must_evidently_have_a_value() {
    for source in [
        "SERVER FUNCTION oops AS Never,",
        "SERVER FUNCTION oops (text AS Text) AS Never,",
        "DATA Caller for (access AS Boolean) WITH [nobody AS Caller for (false)],
         SERVER FUNCTION caller (access AS Boolean) AS Caller for (access),",
    ] {
        let error = check(source).unwrap_err();
        assert!(
            error.contains("is `SERVER`, so its type must evidently have a value"),
            "{error}"
        );
    }
    for source in [
        "SERVER FUNCTION count AS Natural,",
        "SERVER FUNCTION names AS List of (Text),",
        "SERVER DATA Account,
         SERVER FUNCTION anyone AS Account,",
        "DATA Caller for (access AS Boolean) WITH [nobody AS Caller for (false)],
         SERVER FUNCTION caller AS Caller for (false),",
    ] {
        check(source).unwrap();
    }
}

#[test]
fn a_callable_type_cant_mention_the_server() {
    let error = check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone AS Account,
         FUNCTION Token AS Type IS Account,
         CALLABLE FUNCTION me AS Token IS anyone,",
    )
    .unwrap_err();
    assert!(
        error.contains(
            "`Account` is `SERVER`, so the type of `me`, which is `CALLABLE`, can't mention it"
        ),
        "{error}"
    );
    // Without `CALLABLE`, only the server calls it.
    check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone AS Account,
         FUNCTION me AS Account IS anyone,",
    )
    .unwrap();
}

#[test]
fn a_function_without_a_body_says_server() {
    assert!(check("FUNCTION read (path AS Text) AS Text,").is_err());
}

#[test]
fn a_callable_type_cant_reach_the_server_through_a_field() {
    let error = check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone AS Account,
         RECORD Profile WITH [named (name AS Text), as (account AS Account)],
         DATA Answer WITH [(profile AS Profile) found, nobody found],
         CALLABLE FUNCTION me AS Answer IS nobody found,",
    )
    .unwrap_err();
    assert!(
        error.contains(
            "`Account` is `SERVER`, so the type of `me`, which is `CALLABLE`, can't reach it, as it does through `Answer`, then `Profile`"
        ),
        "{error}"
    );
}
