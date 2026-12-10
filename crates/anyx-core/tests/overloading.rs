//! Functions sharing a name, such as `path of _`, told apart by the types
//! they take.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const RECORDS: &str = "
    RECORD Details : Type WITH {path (path : Text), size (size : Natural) bytes},
    RECORD Link : Type WITH {path (path : Text), target (target : Text)},
    FUNCTION path of (details : Details) : Text
      = (MATCH details WITH [WHEN { path (path), ETC } THEN path]),
    FUNCTION path of (link : Link) : Text
      = (MATCH link WITH [WHEN { path (path), target (target) } THEN target]),";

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
        FUNCTION of details : Text = path of { path "a.rs", size 3 bytes },
        FUNCTION of link : Text = path of { path "b", target "a.rs" },"#;
    check(source).unwrap();
    assert_eq!(body(source, "of details"), Term::Text("a.rs".to_owned()));
    assert_eq!(body(source, "of link"), Term::Text("a.rs".to_owned()));
}

#[test]
fn the_picking_type_can_be_at_any_position() {
    let source = r#"
        DATA Plain : Type WITH [plain : Plain],
        DATA Loud : Type WITH [loud : Loud],
        FUNCTION show (text : Text) in (style : Plain) : Natural = 1,
        FUNCTION show (text : Text) in (style : Loud) : Natural = 2,
        FUNCTION quiet : Natural = show "x" in (plain),
        FUNCTION shouted : Natural = show "x" in (loud),"#;
    check(source).unwrap();
    assert_eq!(body(source, "quiet"), Term::Natural(1));
    assert_eq!(body(source, "shouted"), Term::Natural(2));
}

#[test]
fn a_parameter_picks_by_its_declared_type() {
    let source = r#"
        FUNCTION target (link : Link) : Text = path of (link),"#;
    check(source).unwrap();
}

#[test]
fn a_literal_picks_by_its_own_type() {
    let source = r#"
        FUNCTION size of (number : Natural) : Natural = number,
        FUNCTION size of (text : Text) : Natural = 0,
        FUNCTION three : Natural = size of 3,
        FUNCTION none : Natural = size of "abc","#;
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
    assert_eq!(body(source, "none"), Term::Natural(0));
}

#[test]
fn an_overload_can_recurse_through_the_shared_name() {
    let source = r#"
        FUNCTION depth of (number : Natural) : Natural = (MATCH number WITH [
          WHEN zero THEN 0,
          WHEN successor of (smaller) THEN depth of (smaller),
        ]),
        FUNCTION depth of (text : Text) : Natural = 0,
        FUNCTION bottom : Natural = depth of 4,"#;
    check(source).unwrap();
    assert_eq!(body(source, "bottom"), Term::Natural(0));
}

#[test]
fn overloads_must_be_apart_somewhere() {
    // An alias names the same type, so the two clash.
    let error = check(
        "FUNCTION Key : Type = Text,
         FUNCTION id of (key : Key) : Text = key,
         FUNCTION id of (text : Text) : Text = text,",
    )
    .unwrap_err();
    assert!(
        error.contains("must take or return different types"),
        "{error}"
    );
    // A type application tells them apart.
    assert_eq!(
        check(
            "FUNCTION first of (texts : List of (Text)) : Natural = 0,
             FUNCTION first of (numbers : List of (Natural)) : Natural = 0,",
        ),
        Ok(())
    );
    let error = check(
        "FUNCTION twice (text : Text) : Text = text,
         FUNCTION twice (other : Text) : Text = other,",
    )
    .unwrap_err();
    assert!(
        error.contains("duplicate declaration of `twice _`"),
        "{error}"
    );
}

#[test]
fn a_call_no_overload_takes_is_an_error() {
    let error = check("FUNCTION wrong : Text = path of \"x\",").unwrap_err();
    assert!(
        error.contains("no one overload of `path of _` takes `Text`"),
        "{error}"
    );
    let error = check(
        "FUNCTION size of (texts : List of (Text)) in (unit : Text) : Natural = 0,
         FUNCTION size of (texts : List of (Text)) in (unit : Natural) : Natural = 0,
         FUNCTION wrong : Natural = size of [] in 3,",
    );
    assert_eq!(error, Ok(()));
    let error = check(
        "FUNCTION size of (texts : Text) in (unit : Text) : Natural = 0,
         FUNCTION size of (texts : Natural) in (unit : Text) : Natural = 0,
         FUNCTION wrong : Natural = size of (MATCH 0 WITH [WHEN zero THEN 0, WHEN successor of (n) THEN n]) in \"x\",",
    )
    .unwrap_err();
    assert!(error.contains("needs a type of its own"), "{error}");
}

#[test]
fn a_constructor_joins_the_overloads_of_its_name() {
    assert_eq!(
        check("DATA Shape : Type WITH [path of (text : Text) : Shape],"),
        Ok(())
    );
}

/// A call of an overloaded name calls only the overload picked, so one
/// overload calling another isn't recursion.
#[test]
fn one_overload_calling_another_is_not_recursion() {
    let source = "
        RECORD Folder : Type WITH {details (details : Details), link (link : Link)},
        FUNCTION details in (folder : Folder) : Details
          = (MATCH folder WITH [WHEN { details (details), ETC } THEN details]),
        FUNCTION path of (folder : Folder) : Text = path of (details in (folder)),";
    assert_eq!(check(source), Ok(()));
    // An overload calling itself still has to descend.
    let looping = "
        RECORD Folder : Type WITH {details (details : Details), link (link : Link)},
        FUNCTION path of (folder : Folder) : Text = path of (folder),";
    let error = check(looping).unwrap_err();
    assert!(error.contains("structural termination"), "{error}");
}
