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
         SERVER FUNCTION account from (token: Text) : Optional (Account),
         CALLABLE FUNCTION signed in (token: Text) : Boolean IS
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
         SERVER FUNCTION anyone : Account,
         FUNCTION anything : Boolean IS ⁽MATCH anyone WITH [],",
    )
    .unwrap_err();
    assert!(error.contains("anything"), "{error}");
}

#[test]
fn a_server_function_must_evidently_have_a_value() {
    for source in [
        "SERVER FUNCTION oops : Never,",
        "SERVER FUNCTION oops (text: Text) : Never,",
        "DATA Caller for (access: Boolean) WITH [nobody : Caller for (false)],
         SERVER FUNCTION caller (access: Boolean) : Caller for (access),",
    ] {
        let error = check(source).unwrap_err();
        assert!(
            error.contains("is `SERVER`, so its type must evidently have a value"),
            "{error}"
        );
    }
    for source in [
        "SERVER FUNCTION count : Natural,",
        "SERVER FUNCTION names : List of (Text),",
        "SERVER DATA Account,
         SERVER FUNCTION anyone : Account,",
        "DATA Caller for (access: Boolean) WITH [nobody : Caller for (false)],
         SERVER FUNCTION caller : Caller for (false),",
    ] {
        check(source).unwrap();
    }
}

#[test]
fn a_callable_type_cant_mention_the_server() {
    let error = check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone : Account,
         FUNCTION Token : Type IS Account,
         CALLABLE FUNCTION me : Token IS anyone,",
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
         SERVER FUNCTION anyone : Account,
         FUNCTION me : Account IS anyone,",
    )
    .unwrap();
}

#[test]
fn a_function_without_a_body_says_server() {
    assert!(check("FUNCTION read (path: Text) : Text,").is_err());
}

#[test]
fn a_callable_type_cant_reach_the_server_through_a_field() {
    let error = check(
        "SERVER DATA Account,
         SERVER FUNCTION anyone : Account,
         RECORD Profile WITH [named (name: Text), as (account: Account)],
         DATA Answer WITH [(profile: Profile) found, nobody found],
         CALLABLE FUNCTION me : Answer IS nobody found,",
    )
    .unwrap_err();
    assert!(
        error.contains(
            "`Account` is `SERVER`, so the type of `me`, which is `CALLABLE`, can't reach it, as it does through `Answer`, then `Profile`"
        ),
        "{error}"
    );
}
