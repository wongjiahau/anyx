//! `[in (paths: List of (Text)) DEFAULT in []]`: a part of a function or a
//! constructor that a call may leave out.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const DATA: &str = "
    DATA Case AS Type WITH [smart case AS Case, any case AS Case],
    SERVER FUNCTION find (pattern AS Text)
        [in (paths AS List of (Text)) DEFAULT in []]
        [with (case AS Case) DEFAULT with (smart case)]
      AS List of (Text),
    DATA Request AS Type WITH [
        search (pattern AS Text) [under (depth AS Natural) DEFAULT under 3] AS Request,
    ],";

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
fn a_call_that_leaves_out_parts_gets_their_defaults() {
    let source = "FUNCTION short AS List of (Text) IS find \"x\",
         FUNCTION some AS List of (Text) IS find \"x\" with (any case),
         FUNCTION all AS List of (Text) IS find \"x\" in [\"src\"] with (smart case),
         FUNCTION written AS List of (Text) IS find \"x\" in [] with (smart case),";
    check(source).unwrap();
    assert_eq!(body(source, "short"), body(source, "written"));
    assert_ne!(body(source, "some"), body(source, "written"));
}

#[test]
fn a_constructor_can_have_optional_parts() {
    let source = "FUNCTION shallow AS Request IS search \"x\",
         FUNCTION written AS Request IS search \"x\" under 3,";
    check(source).unwrap();
    assert_eq!(body(source, "shallow"), body(source, "written"));
}

#[test]
fn a_default_is_checked_and_names_no_parameter() {
    let error = check(
        "FUNCTION wrong (pattern AS Text) [in (paths AS List of (Text)) DEFAULT in 3] AS Text IS pattern,",
    )
    .unwrap_err();
    assert!(error.contains("default paths of wrong"), "{error}");
    let error = check(
        "FUNCTION wrong (item AS Type) [holding (value AS item) DEFAULT holding 3] AS Type IS item,",
    )
    .unwrap_err();
    assert!(error.contains("depends on the parameter `item`"), "{error}");
}

#[test]
fn only_functions_and_constructors_have_optional_parts() {
    for source in [
        "DATA Box [of (item AS Type) DEFAULT of Text] AS Type WITH [],",
        "RECORD Pair AS Type WITH {first (x AS Text) [then (y AS Text) DEFAULT then \"\"]},",
    ] {
        assert!(check(source).is_err(), "{source}");
    }
    // A shorter form can't be another declaration's name.
    let error = check("FUNCTION find (pattern AS Text) AS Text IS pattern,").unwrap_err();
    assert!(error.contains("find _"), "{error}");
}
