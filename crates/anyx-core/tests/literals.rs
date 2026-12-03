//! Literals: `3` of the built-in `Natural` (the same value as `successor
//! of (successor of (successor of (zero)))`) or `Integer`, `"src"` of
//! `Text`, and `[a, b]` of `List of _`.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const DATA: &str = "
    DATA (left AS Natural) equals (right AS Natural) AS Type WITH [
        reflexivity of (number AS Natural) AS ((number) equals (number)),
    ],
    DATA Vector of (length AS Natural) AS Type WITH [
        empty AS Vector of (zero),
        prepend length (length AS Natural) value (first AS Natural) tail (rest AS Vector of (length))
            AS Vector of (successor of (length)),
    ],
    FUNCTION (left AS Natural) plus (right AS Natural) AS Natural
        IS (MATCH left WITH [
            WHEN zero THEN right,
            WHEN successor of (previous) THEN (successor of ((previous) plus (right))),
        ]),";

fn lowered(source: &str) -> Result<Document, String> {
    let parsed = parse_document(&format!("{DATA}\n{source}"));
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let lowered = lower_document(&parsed.document.unwrap()).map_err(|error| error.message)?;
    Ok(Document::try_from(&lowered).unwrap())
}

fn check(source: &str) -> Result<(), String> {
    let document = lowered(source)?;
    TypeChecker::default()
        .check_document(&document)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn body(source: &str, name: &str) -> Term {
    let document = lowered(source).unwrap();
    let checker = TypeChecker::default().check_document(&document).unwrap();
    document
        .declarations
        .iter()
        .find_map(|declaration| match declaration {
            Declaration::Function { signature, body } if signature.name == name => {
                Some(checker.normalize(body).unwrap())
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn a_literal_is_the_same_value_as_its_constructors() {
    check(
        "FUNCTION three is three AS ((3) equals (successor of (successor of (successor of (zero)))))
            IS (reflexivity of (3)),
         FUNCTION zero is zero AS ((0) equals (zero)) IS (reflexivity of (zero)),",
    )
    .unwrap();
    assert!(check("FUNCTION wrong AS ((3) equals (2)) IS (reflexivity of (3)),").is_err());
}

#[test]
fn arithmetic_on_literals_computes_by_peeling() {
    check("FUNCTION sum AS (((2) plus (3)) equals (5)) IS (reflexivity of (5)),").unwrap();
    assert_eq!(
        body("FUNCTION sum AS Natural IS (2) plus (3),", "sum"),
        Term::Natural(5)
    );
    // A large literal stays one number: only the left side is peeled.
    assert_eq!(
        body(
            "FUNCTION big AS Natural IS (1) plus (10000000000000000000000000),",
            "big"
        ),
        Term::Natural(10000000000000000000000001)
    );
}

/// `_ is the same text as _` compares two literals character for character,
/// and waits on an unknown one.
#[test]
fn text_equality_computes_on_literals() {
    let constructor = |name: &str| {
        Term::Global(anyx_core::kernel::Global {
            name: name.into(),
            kind: anyx_core::lowering::GlobalKind::Constructor,
        })
    };
    assert_eq!(
        body(
            r#"FUNCTION same AS Boolean IS "S1" is the same text as "S1","#,
            "same"
        ),
        constructor("true")
    );
    assert_eq!(
        body(
            r#"FUNCTION different AS Boolean IS "S1" is the same text as "S2","#,
            "different"
        ),
        constructor("false")
    );
    // Composed é and e with a combining accent are different texts.
    assert_eq!(
        body(
            "FUNCTION accents AS Boolean IS \"\u{e9}\" is the same text as \"e\u{301}\",",
            "accents"
        ),
        constructor("false")
    );
    check(r#"FUNCTION waits (name AS Text) AS Boolean IS (name) is the same text as "S1","#)
        .unwrap();
}

/// Computed on the numbers, not by counting down: a billion is no deeper
/// than one.
#[test]
fn at_most_computes_on_literals() {
    let constructor = |name: &str| {
        Term::Global(anyx_core::kernel::Global {
            name: name.into(),
            kind: anyx_core::lowering::GlobalKind::Constructor,
        })
    };
    for (left, right, answer) in [
        (0, 0, "true"),
        (80, 100, "true"),
        (100, 100, "true"),
        (101, 100, "false"),
        (1_000_000_000, 999_999_999, "false"),
    ] {
        assert_eq!(
            body(
                &format!("FUNCTION answer AS Boolean IS ({left}) is at most ({right}),"),
                "answer"
            ),
            constructor(answer),
            "{left} is at most {right}"
        );
    }
    check("FUNCTION waits (level AS Natural) AS Boolean IS (level) is at most 100,").unwrap();
}

#[test]
fn a_match_peels_a_literal() {
    assert_eq!(
        body(
            "FUNCTION predecessor of (number AS Natural) AS Natural
                IS (MATCH number WITH [WHEN zero THEN zero, WHEN successor of (previous) THEN previous]),
             FUNCTION two AS Natural IS predecessor of (3),",
            "two"
        ),
        Term::Natural(2)
    );
}

#[test]
fn a_literal_is_an_index() {
    check(
        "FUNCTION pair AS Vector of (2)
            IS (prepend length (1) value (7) tail (prepend length (0) value (8) tail (empty))),
         FUNCTION first of (vector AS Vector of (2)) AS Natural
            IS (MATCH vector WITH [WHEN prepend length (length) value (first) tail (rest) THEN first]),",
    )
    .unwrap();
    assert!(
        check(
            "FUNCTION pair AS Vector of (3)
                IS (prepend length (1) value (7) tail (prepend length (0) value (8) tail (empty))),"
        )
        .is_err()
    );
}

#[test]
fn natural_is_built_in() {
    let error = check("DATA Natural AS Type WITH [],").unwrap_err();
    assert!(error.contains("Natural"), "{error}");
    let error =
        check("FUNCTION huge AS Natural IS 340282366920938463463374607431768211456,").unwrap_err();
    assert!(error.contains("too large"), "{error}");
}

#[test]
fn text_and_integer_literals_have_fixed_types() {
    check(
        "FUNCTION source AS Text IS \"src\",
         FUNCTION offset AS Integer IS -3,
         FUNCTION count AS Integer IS 3,",
    )
    .unwrap();
    assert!(check("FUNCTION wrong AS Natural IS -3,").is_err());
    assert!(check("FUNCTION wrong AS Text IS 3,").is_err());
    assert!(check("FUNCTION wrong AS Integer IS \"3\",").is_err());
}

#[test]
fn a_literal_type_cannot_be_matched_or_redeclared() {
    // With literals, an empty match on `Text` would prove anything.
    let error = check(
        "DATA Never AS Type WITH [],
         FUNCTION absurd AS Never IS (MATCH \"x\" WITH []),",
    )
    .unwrap_err();
    assert!(error.contains("absurd"), "{error}");
    for declaration in [
        "DATA Text AS Type WITH [],",
        "DATA Integer AS Type WITH [],",
        "DATA List of (item AS Type) AS Type WITH [],",
    ] {
        assert!(check(declaration).is_err(), "{declaration}");
    }
}

#[test]
fn different_literals_are_different_indices() {
    check(
        "DATA Named (name AS Text) AS Type WITH [named src AS Named (\"src\")],
         FUNCTION src AS Named (\"src\") IS named src,",
    )
    .unwrap();
    assert!(
        check(
            "DATA Named (name AS Text) AS Type WITH [named src AS Named (\"src\")],
             FUNCTION lib AS Named (\"lib\") IS named src,"
        )
        .is_err()
    );
}

#[test]
fn a_list_literal_checks_each_element() {
    check(
        "FUNCTION paths AS List of (Text) IS [\"src\", \"tests\"],
         FUNCTION none AS List of (Natural) IS [],
         FUNCTION nested AS List of (List of (Natural)) IS [[1, 2], []],",
    )
    .unwrap();
    assert!(check("FUNCTION wrong AS List of (Text) IS [\"src\", 3],").is_err());
    assert!(check("FUNCTION wrong AS Text IS [\"src\"],").is_err());
}

/// A `MATCH` takes a `[ ]` literal apart as the list constructors, when
/// the case doesn't use the item type the literal leaves unsaid.
#[test]
fn a_match_takes_a_list_literal_apart() {
    let length = "FUNCTION length of (items AS List of (Natural)) AS Natural IS ⁽MATCH items WITH [
        WHEN empty list of (item) THEN 0,
        WHEN list of (item) starting (first) then (rest) THEN (length of (rest)) plus (1),
    ],";
    assert_eq!(
        body(
            &format!("{length} FUNCTION three AS Natural IS length of [4, 5, 6],"),
            "three"
        ),
        Term::Natural(3)
    );
    // A case that uses the item type waits.
    let rebuilt =
        "FUNCTION again (items AS List of (Natural)) AS List of (Natural) IS ⁽MATCH items WITH [
        WHEN empty list of (item) THEN empty list of (item),
        WHEN list of (item) starting (first) then (rest) THEN items,
    ],
    FUNCTION none AS List of (Natural) IS again [],";
    assert!(matches!(body(rebuilt, "none"), Term::Match { .. }));
}
