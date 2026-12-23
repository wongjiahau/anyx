//! Literals: `3` of the built-in `Natural` (the same value as `successor
//! of (successor of (successor of (zero)))`) or `Integer`, `"src"` of
//! `Text`, and `[a, b]` of `List of _`.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const DATA: &str = "
    DATA (left : Natural) equals (right : Natural) : Type WITH [
        reflexivity of (number : Natural) : ((number) equals (number)),
    ],
    DATA Vector of (length : Natural) : Type WITH [
        empty : Vector of (zero),
        prepend length (length : Natural) value (first : Natural) tail (rest : Vector of (length))
            : Vector of (successor of (length)),
    ],
    (left : Natural) plus (right : Natural) : Natural
        = (MATCH left WITH [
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
        "three is three : ((3) equals (successor of (successor of (successor of (zero)))))
            = (reflexivity of (3)),
         zero is zero : ((0) equals (zero)) = (reflexivity of (zero)),",
    )
    .unwrap();
    assert!(check("wrong : ((3) equals (2)) = (reflexivity of (3)),").is_err());
}

#[test]
fn arithmetic_on_literals_computes_by_peeling() {
    check("sum : (((2) plus (3)) equals (5)) = (reflexivity of (5)),").unwrap();
    assert_eq!(
        body("sum : Natural = (2) plus (3),", "sum"),
        Term::Natural(5)
    );
    // A large literal stays one number: only the left side is peeled.
    assert_eq!(
        body(
            "big : Natural = (1) plus (10000000000000000000000000),",
            "big"
        ),
        Term::Natural(10000000000000000000000001)
    );
}

/// `_ = _` on `Text` compares two literals character for character, and
/// waits on an unknown one.
#[test]
fn text_equality_computes_on_literals() {
    let constructor = |name: &str| {
        Term::Global(anyx_core::kernel::Global {
            name: name.into(),
            kind: anyx_core::lowering::GlobalKind::Constructor,
        })
    };
    assert_eq!(
        body(r#"same : Boolean = ⁽"S1" = "S1","#, "same"),
        constructor("true")
    );
    assert_eq!(
        body(r#"different : Boolean = ⁽"S1" = "S2","#, "different"),
        constructor("false")
    );
    // Composed é and e with a combining accent are different texts.
    assert_eq!(
        body("accents : Boolean = ⁽\"\u{e9}\" = \"e\u{301}\",", "accents"),
        constructor("false")
    );
    check(r#"waits (name : Text) : Boolean = ⁽(name) = "S1","#).unwrap();
}

#[test]
fn a_match_peels_a_literal() {
    assert_eq!(
        body(
            "predecessor of (number : Natural) : Natural
                = (MATCH number WITH [WHEN zero THEN zero, WHEN successor of (previous) THEN previous]),
             two : Natural = predecessor of (3),",
            "two"
        ),
        Term::Natural(2)
    );
}

#[test]
fn a_literal_is_an_index() {
    check(
        "pair : Vector of (2)
            = (prepend length (1) value (7) tail (prepend length (0) value (8) tail (empty))),
         first of (vector : Vector of (2)) : Natural
            = (MATCH vector WITH [WHEN prepend length (length) value (first) tail (rest) THEN first]),",
    )
    .unwrap();
    assert!(
        check(
            "pair : Vector of (3)
                = (prepend length (1) value (7) tail (prepend length (0) value (8) tail (empty))),"
        )
        .is_err()
    );
}

#[test]
fn natural_is_built_in() {
    let error = check("DATA Natural : Type WITH [],").unwrap_err();
    assert!(error.contains("Natural"), "{error}");
    let error = check("huge : Natural = 340282366920938463463374607431768211456,").unwrap_err();
    assert!(error.contains("too large"), "{error}");
}

#[test]
fn text_and_integer_literals_have_fixed_types() {
    check(
        "source : Text = \"src\",
         offset : Integer = -3,
         count : Integer = 3,",
    )
    .unwrap();
    assert!(check("wrong : Natural = -3,").is_err());
    assert!(check("wrong : Text = 3,").is_err());
    assert!(check("wrong : Integer = \"3\",").is_err());
}

#[test]
fn a_literal_type_cannot_be_matched_or_redeclared() {
    // With literals, an empty match on `Text` would prove anything.
    let error = check(
        "DATA Never : Type WITH [],
         absurd : Never = (MATCH \"x\" WITH []),",
    )
    .unwrap_err();
    assert!(error.contains("absurd"), "{error}");
    for declaration in [
        "DATA Text : Type WITH [],",
        "DATA Integer : Type WITH [],",
        "DATA List of (item : Type) : Type WITH [],",
    ] {
        assert!(check(declaration).is_err(), "{declaration}");
    }
}

#[test]
fn different_literals_are_different_indices() {
    check(
        "DATA Named (name : Text) : Type WITH [named src : Named (\"src\")],
         src : Named (\"src\") = named src,",
    )
    .unwrap();
    assert!(
        check(
            "DATA Named (name : Text) : Type WITH [named src : Named (\"src\")],
             lib : Named (\"lib\") = named src,"
        )
        .is_err()
    );
}

#[test]
fn a_list_literal_checks_each_element() {
    check(
        "paths : List of (Text) = [\"src\", \"tests\"],
         none : List of (Natural) = [],
         nested : List of (List of (Natural)) = [[1, 2], []],",
    )
    .unwrap();
    assert!(check("wrong : List of (Text) = [\"src\", 3],").is_err());
    assert!(check("wrong : Text = [\"src\"],").is_err());
}

/// A `MATCH` takes a `[ ]` literal apart as the list constructors, when
/// the case doesn't use the item type the literal leaves unsaid.
#[test]
fn a_match_takes_a_list_literal_apart() {
    let length = "length of (items : List of (Natural)) : Natural = ⁽MATCH items WITH [
        WHEN empty list of (item) THEN 0,
        WHEN list of (item) starting (first) then (rest) THEN (length of (rest)) plus (1),
    ],";
    assert_eq!(
        body(
            &format!("{length} three : Natural = length of [4, 5, 6],"),
            "three"
        ),
        Term::Natural(3)
    );
    // A case that uses the item type waits.
    let rebuilt = "again (items : List of (Natural)) : List of (Natural) = ⁽MATCH items WITH [
        WHEN empty list of (item) THEN empty list of (item),
        WHEN list of (item) starting (first) then (rest) THEN items,
    ],
    none : List of (Natural) = again [],";
    assert!(matches!(body(rebuilt, "none"), Term::Match { .. }));
}

#[test]
fn a_literal_text_is_counted_in_bytes() {
    let source = "
DATA Proof that (claim : Boolean) : Type WITH [obvious : Proof that (true)],
three each : Proof that (bytes in \"你好\" <= 6) = obvious,
unknown (text : Text) : Natural = bytes in (text),
";
    let checked = anyx_core::files::single("main.anyx", source).and_then(|files| files.check());
    assert_eq!(checked.err(), None);
    let short = source.replace("<= 6", "<= 5");
    let checked = anyx_core::files::single("main.anyx", &short).and_then(|files| files.check());
    assert!(checked.is_err());
}
