//! The prelude's `_ <= _` on `Natural`: defined by recursion, and computed
//! in one step by the kernel when both sides are literals.

use anyx_core::{
    files,
    kernel::{Declaration, Global, Term},
    lowering::GlobalKind,
};

/// The normal form of the body of `name` in `source`.
fn body(source: &str, name: &str) -> Term {
    let checked = files::single("main.anyx", source)
        .and_then(|files| files.check())
        .map_err(|error| error.message)
        .unwrap();
    let body = checked
        .document
        .declarations
        .iter()
        .find_map(|declaration| match declaration {
            Declaration::Function { signature, body } if signature.name == name => Some(body),
            _ => None,
        })
        .unwrap();
    // A parameter stays an unknown local.
    let parameters = name.matches('_').count();
    let locals: Vec<Term> = (0..parameters)
        .map(|position| Term::Local(anyx_core::kernel::Index(parameters - 1 - position)))
        .collect();
    checked
        .checker
        .normalize_open(body, &locals, parameters)
        .unwrap()
}

fn boolean(answer: bool) -> Term {
    Term::Global(Global {
        name: if answer { "true" } else { "false" }.into(),
        kind: GlobalKind::Constructor,
    })
}

/// Computed on the numbers, not by counting down: a billion is no deeper
/// than one.
#[test]
fn literals_are_compared_in_one_step() {
    for (left, right, answer) in [
        (0, 0, true),
        (80, 100, true),
        (100, 100, true),
        (101, 100, false),
        (1_000_000_000, 999_999_999, false),
    ] {
        assert_eq!(
            body(
                &format!("FUNCTION answer : Boolean = ⁽({left}) <= ({right}),"),
                "answer"
            ),
            boolean(answer),
            "{left} <= {right}"
        );
    }
}

/// The definition gives `_ <= _` its meaning where a side is unknown, so
/// zero is at most any number, and one more on each side compares the
/// same.
#[test]
fn the_definition_computes_on_unknown_numbers() {
    assert_eq!(
        body(
            "FUNCTION least (number : Natural) : Boolean = ⁽(0) <= (number),",
            "least _"
        ),
        boolean(true)
    );
    assert_eq!(
        body(
            "FUNCTION never (number : Natural) : Boolean = ⁽(successor of (number)) <= (0),",
            "never _"
        ),
        boolean(false)
    );
}

/// The kernel's shortcut is the prelude's `_ <= _`, so a file can't declare
/// another on `Natural` that the shortcut would answer for.
#[test]
fn a_file_cannot_redeclare_it() {
    let error = files::single(
        "main.anyx",
        "FUNCTION ((left : Natural) <= (right : Natural)) : Boolean = false,",
    )
    .and_then(|files| files.check())
    .map(|_| ())
    .unwrap_err();
    assert!(
        error.message.contains("duplicate declaration of `_ <= _`"),
        "{}",
        error.message
    );
}
