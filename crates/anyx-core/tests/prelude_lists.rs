//! The prelude's list functions, on `[ ]` literals and on lists built with
//! the constructors alike. A literal alone doesn't say its item type, so a
//! generic function's list is written with one: `([1, 2] AS List of
//! (Natural))`.

use anyx_core::{
    files,
    kernel::{Declaration, Global, Term},
    lowering::GlobalKind,
};

/// The normal form of `FUNCTION value AS (type) IS (expression)`.
fn value(r#type: &str, expression: &str) -> Term {
    let source = format!("FUNCTION value AS {type} IS {expression},");
    let checked = files::single("main.anyx", &source)
        .and_then(|files| files.check())
        .map_err(|error| error.message)
        .unwrap();
    let body = checked
        .document
        .declarations
        .iter()
        .find_map(|declaration| match declaration {
            Declaration::Function { signature, body } if signature.name == "value" => Some(body),
            _ => None,
        })
        .unwrap();
    checked.checker.normalize(body).unwrap()
}

fn naturals(numbers: &[u128]) -> Term {
    Term::List(numbers.iter().copied().map(Term::Natural).collect())
}

fn boolean(answer: bool) -> Term {
    Term::Global(Global {
        name: if answer { "true" } else { "false" }.into(),
        kind: GlobalKind::Constructor,
    })
}

#[test]
fn lists_are_joined_changed_and_filtered() {
    let list = "List of (Natural)";
    assert_eq!(
        value(list, "([1, 2] AS List of (Natural)) joined with [3]"),
        naturals(&[1, 2, 3])
    );
    assert_eq!(
        value(
            list,
            "([[1], [], [2, 3]] AS List of (List of (Natural))) joined together"
        ),
        naturals(&[1, 2, 3])
    );
    assert_eq!(
        value(
            list,
            "([1, 2] AS List of (Natural)) each as (Natural) by (LAMBDA n IS n + 1)"
        ),
        naturals(&[2, 3])
    );
    // The result's item type is the body's: `Natural`, then `Text`.
    assert_eq!(
        value(
            list,
            "([1, 2] AS List of (Natural)) each turned into (LAMBDA n IS n + 1)"
        ),
        naturals(&[2, 3])
    );
    assert_eq!(
        value(
            "List of (Text)",
            r#"([1, 2] AS List of (Natural)) each turned into (LAMBDA n IS "x")"#
        ),
        Term::List(vec![Term::Text("x".into()), Term::Text("x".into())])
    );
    assert_eq!(
        value(
            list,
            "([0, 1, 0] AS List of (Natural)) keeping only (LAMBDA n IS ⁽MATCH n WITH [WHEN zero THEN false, WHEN other THEN true])"
        ),
        naturals(&[1])
    );
    // Built with the constructors, it is the same list.
    assert_eq!(
        value(
            list,
            "(list of (Natural) starting 1 then (empty list of (Natural))) joined with []"
        ),
        naturals(&[1])
    );
}

#[test]
fn lists_answer_questions_about_their_items() {
    assert_eq!(
        value("Boolean", r#"["a", "b"] includes "b""#),
        boolean(true)
    );
    assert_eq!(
        value("Boolean", r#"["a", "b"] includes "c""#),
        boolean(false)
    );
    assert_eq!(value("Boolean", r#"[] includes "c""#), boolean(false));
    let zero = "(LAMBDA n IS ⁽MATCH n WITH [WHEN zero THEN true, WHEN other THEN false])";
    assert_eq!(
        value(
            "Boolean",
            &format!("([1, 0] AS List of (Natural)) has one where {zero}")
        ),
        boolean(true)
    );
    assert_eq!(
        value(
            "Boolean",
            &format!("([1, 0] AS List of (Natural)) all pass {zero}")
        ),
        boolean(false)
    );
    assert_eq!(
        value(
            "Boolean",
            &format!("([] AS List of (Natural)) all pass {zero}")
        ),
        boolean(true)
    );
}
