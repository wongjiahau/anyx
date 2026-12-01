//! Functions sharing a name, such as `path of _`, told apart by the types
//! they take.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const RECORDS: &str = "
    RECORD Details AS Type WITH [path (path AS Text), size (size AS Natural) bytes],
    RECORD Link AS Type WITH [path (path AS Text), target (target AS Text)],
    FUNCTION path of (details AS Details) AS Text
      IS (MATCH details WITH [WHEN { path (path), ETC } THEN path]),
    FUNCTION path of (link AS Link) AS Text
      IS (MATCH link WITH [WHEN { path (path), target (target) } THEN target]),";

fn lowered(source: &str) -> Result<Document, String> {
    let parsed = parse_document(&format!("{RECORDS}\n{source}"));
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let lowered = lower_document(&parsed.document.unwrap()).map_err(|error| error.message)?;
    Ok(Document::try_from(&lowered).unwrap())
}

fn check(source: &str) -> Result<(), String> {
    TypeChecker::default()
        .check_document(&lowered(source)?)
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
fn a_call_picks_the_overload_its_argument_types_name() {
    let source = r#"
        FUNCTION of details AS Text IS path of { path "a.rs", size 3 bytes },
        FUNCTION of link AS Text IS path of { path "b", target "a.rs" },"#;
    check(source).unwrap();
    assert_eq!(body(source, "of details"), Term::Text("a.rs".to_owned()));
    assert_eq!(body(source, "of link"), Term::Text("a.rs".to_owned()));
}

#[test]
fn the_picking_type_can_be_at_any_position() {
    let source = r#"
        DATA Plain AS Type WITH [plain AS Plain],
        DATA Loud AS Type WITH [loud AS Loud],
        FUNCTION show (text AS Text) in (style AS Plain) AS Natural IS 1,
        FUNCTION show (text AS Text) in (style AS Loud) AS Natural IS 2,
        FUNCTION quiet AS Natural IS show "x" in (plain),
        FUNCTION shouted AS Natural IS show "x" in (loud),"#;
    check(source).unwrap();
    assert_eq!(body(source, "quiet"), Term::Natural(1));
    assert_eq!(body(source, "shouted"), Term::Natural(2));
}

#[test]
fn a_parameter_picks_by_its_declared_type() {
    let source = r#"
        FUNCTION target (link AS Link) AS Text IS path of (link),"#;
    check(source).unwrap();
}

#[test]
fn a_literal_picks_by_its_own_type() {
    let source = r#"
        FUNCTION size of (number AS Natural) AS Natural IS number,
        FUNCTION size of (text AS Text) AS Natural IS 0,
        FUNCTION three AS Natural IS size of 3,
        FUNCTION none AS Natural IS size of "abc","#;
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
    assert_eq!(body(source, "none"), Term::Natural(0));
}

#[test]
fn an_overload_can_recurse_through_the_shared_name() {
    let source = r#"
        FUNCTION depth of (number AS Natural) AS Natural IS (MATCH number WITH [
          WHEN zero THEN 0,
          WHEN successor of (smaller) THEN depth of (smaller),
        ]),
        FUNCTION depth of (text AS Text) AS Natural IS 0,
        FUNCTION bottom AS Natural IS depth of 4,"#;
    check(source).unwrap();
    assert_eq!(body(source, "bottom"), Term::Natural(0));
}

#[test]
fn overloads_must_be_apart_somewhere() {
    // An alias names the same type, so the two clash.
    let error = check(
        "FUNCTION Key AS Type IS Text,
         FUNCTION id of (key AS Key) AS Text IS key,
         FUNCTION id of (text AS Text) AS Text IS text,",
    )
    .unwrap_err();
    assert!(
        error.contains("must take or return different types"),
        "{error}"
    );
    // A type application tells them apart.
    assert_eq!(
        check(
            "FUNCTION first of (texts AS List of (Text)) AS Natural IS 0,
             FUNCTION first of (numbers AS List of (Natural)) AS Natural IS 0,",
        ),
        Ok(())
    );
    let error = check(
        "FUNCTION twice (text AS Text) AS Text IS text,
         FUNCTION twice (other AS Text) AS Text IS other,",
    )
    .unwrap_err();
    assert!(
        error.contains("duplicate declaration of `twice _`"),
        "{error}"
    );
}

#[test]
fn a_call_no_overload_takes_is_an_error() {
    let error = check("FUNCTION wrong AS Text IS path of \"x\",").unwrap_err();
    assert!(
        error.contains("no one overload of `path of _` takes `Text`"),
        "{error}"
    );
    let error = check(
        "FUNCTION size of (texts AS List of (Text)) in (unit AS Text) AS Natural IS 0,
         FUNCTION size of (texts AS List of (Text)) in (unit AS Natural) AS Natural IS 0,
         FUNCTION wrong AS Natural IS size of [] in 3,",
    );
    assert_eq!(error, Ok(()));
    let error = check(
        "FUNCTION size of (texts AS Text) in (unit AS Text) AS Natural IS 0,
         FUNCTION size of (texts AS Natural) in (unit AS Text) AS Natural IS 0,
         FUNCTION wrong AS Natural IS size of (MATCH 0 WITH [WHEN zero THEN 0, WHEN successor of (n) THEN n]) in \"x\",",
    )
    .unwrap_err();
    assert!(error.contains("needs a type of its own"), "{error}");
}

#[test]
fn a_constructor_joins_the_overloads_of_its_name() {
    assert_eq!(
        check("DATA Shape AS Type WITH [path of (text AS Text) AS Shape],"),
        Ok(())
    );
}

#[test]
fn an_overloaded_name_has_no_optional_parts() {
    let error = check(
        "FUNCTION find (pattern AS Text) [in (paths AS List of (Text)) DEFAULT in []] AS Text IS pattern,
         FUNCTION find (pattern AS Natural) in (paths AS List of (Text)) AS Text IS \"x\",",
    )
    .unwrap_err();
    assert!(error.contains("so it has no optional parts"), "{error}");
}
