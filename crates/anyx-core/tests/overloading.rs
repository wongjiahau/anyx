//! Functions sharing a name, such as `path of _`, told apart by the types
//! they take.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const RECORDS: &str = "
    Details : Type = ⁽RECORD {path (path : Text), size (size : Natural) bytes},
    Link : Type = ⁽RECORD {path (path : Text), target (target : Text)},
    path of (details : Details) : Text
      = (MATCH details WITH [WHEN { path (path), ETC } THEN path]),
    path of (link : Link) : Text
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
        of details : Text = path of { path "a.rs", size 3 bytes },
        of link : Text = path of { path "b", target "a.rs" },"#;
    check(source).unwrap();
    assert_eq!(body(source, "of details"), Term::Text("a.rs".to_owned()));
    assert_eq!(body(source, "of link"), Term::Text("a.rs".to_owned()));
}

#[test]
fn the_picking_type_can_be_at_any_position() {
    let source = r#"
        DATA Plain : Type WITH [plain : Plain],
        DATA Loud : Type WITH [loud : Loud],
        show (text : Text) in (style : Plain) : Natural = 1,
        show (text : Text) in (style : Loud) : Natural = 2,
        quiet : Natural = show "x" in (plain),
        shouted : Natural = show "x" in (loud),"#;
    check(source).unwrap();
    assert_eq!(body(source, "quiet"), Term::Natural(1));
    assert_eq!(body(source, "shouted"), Term::Natural(2));
}

#[test]
fn a_parameter_picks_by_its_declared_type() {
    let source = r#"
        target (link : Link) : Text = path of (link),"#;
    check(source).unwrap();
}

#[test]
fn a_literal_picks_by_its_own_type() {
    let source = r#"
        size of (number : Natural) : Natural = number,
        size of (text : Text) : Natural = 0,
        three : Natural = size of 3,
        none : Natural = size of "abc","#;
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
    assert_eq!(body(source, "none"), Term::Natural(0));
}

#[test]
fn an_overload_can_recurse_through_the_shared_name() {
    let source = r#"
        depth of (number : Natural) : Natural = (MATCH number WITH [
          WHEN zero THEN 0,
          WHEN successor of (smaller) THEN depth of (smaller),
        ]),
        depth of (text : Text) : Natural = 0,
        bottom : Natural = depth of 4,"#;
    check(source).unwrap();
    assert_eq!(body(source, "bottom"), Term::Natural(0));
}

#[test]
fn overloads_must_be_apart_somewhere() {
    // An alias names the same type, so the two clash.
    let error = check(
        "Key : Type = Text,
         id of (key : Key) : Text = key,
         id of (text : Text) : Text = text,",
    )
    .unwrap_err();
    assert!(
        error.contains("must take or return different types"),
        "{error}"
    );
    // A type application tells them apart.
    assert_eq!(
        check(
            "first of (texts : List of (Text)) : Natural = 0,
             first of (numbers : List of (Natural)) : Natural = 0,",
        ),
        Ok(())
    );
    let error = check(
        "twice (text : Text) : Text = text,
         twice (other : Text) : Text = other,",
    )
    .unwrap_err();
    assert!(
        error.contains("duplicate declaration of `twice _`"),
        "{error}"
    );
}

#[test]
fn a_call_no_overload_takes_is_an_error() {
    let error = check("wrong : Text = path of \"x\",").unwrap_err();
    assert!(
        error.contains("no one overload of `path of _` takes `Text`"),
        "{error}"
    );
    let error = check(
        "size of (texts : List of (Text)) in (unit : Text) : Natural = 0,
         size of (texts : List of (Text)) in (unit : Natural) : Natural = 0,
         wrong : Natural = size of [] in 3,",
    );
    assert_eq!(error, Ok(()));
    let error = check(
        "size of (texts : Text) in (unit : Text) : Natural = 0,
         size of (texts : Natural) in (unit : Text) : Natural = 0,
         wrong : Natural = size of (MATCH 0 WITH [WHEN zero THEN 0, WHEN successor of (n) THEN n]) in \"x\",",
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
        Folder : Type = ⁽RECORD {details (details : Details), link (link : Link)},
        details in (folder : Folder) : Details
          = (MATCH folder WITH [WHEN { details (details), ETC } THEN details]),
        path of (folder : Folder) : Text = path of (details in (folder)),";
    assert_eq!(check(source), Ok(()));
    // An overload calling itself still has to descend.
    let looping = "
        Folder : Type = ⁽RECORD {details (details : Details), link (link : Link)},
        path of (folder : Folder) : Text = path of (folder),";
    let error = check(looping).unwrap_err();
    assert!(error.contains("structural termination"), "{error}");
}
