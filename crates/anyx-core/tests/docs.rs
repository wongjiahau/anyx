//! Docs: a `#` line before a declaration, or first in a constructor's or a
//! field's head, kept by what it documents.

use anyx_core::{
    kernel::{Document, TypeChecker},
    lowering::{self, lower_document},
    parser::parse_document,
};

fn lowered(source: &str) -> Result<lowering::Document, String> {
    let parsed = parse_document(source);
    assert!(
        parsed.syntax_errors.is_empty(),
        "{:?}",
        parsed.syntax_errors
    );
    let document = parsed.document.map_err(|error| error.render(source, "x"))?;
    lower_document(&document).map_err(|error| error.message)
}

const SOURCE: &str = "
# A colour of paint.
PUBLIC DATA Colour WITH [
  # The colour of fire.
  # And of roses.
  red,
  green,
  # Mixed to order.
  mix of (n AS Natural),
],

# How much to paint.
RECORD Job WITH [
  # Coats, one at a time.
  coats (n AS Natural),
  # The colour.
  .(colour AS Colour),
],

# The favourite.
FUNCTION favourite AS Colour IS red,
";

#[test]
fn docs_are_kept_by_what_they_document() {
    let lowered = lowered(SOURCE).unwrap();
    TypeChecker::default()
        .check_document(&Document::try_from(&lowered).unwrap())
        .unwrap();
    let docs = &lowered.docs;
    let doc = |name: &str| docs.declarations.get(name).map(String::as_str);
    assert_eq!(doc("Colour"), Some("A colour of paint."));
    assert_eq!(doc("red"), Some("The colour of fire.\nAnd of roses."));
    assert_eq!(doc("green"), None);
    assert_eq!(doc("mix of _"), Some("Mixed to order."));
    assert_eq!(doc("Job"), Some("How much to paint."));
    assert_eq!(doc("favourite"), Some("The favourite."));
    let field = |binder: &str| {
        docs.fields
            .get(&("Job".to_owned(), binder.to_owned()))
            .map(String::as_str)
    };
    assert_eq!(field("n"), Some("Coats, one at a time."));
    assert_eq!(field("colour"), Some("The colour."));
}

#[test]
fn a_doc_inside_a_head_is_refused() {
    let error = lowered("DATA Shape WITH [circle of (r AS Natural) # radius\n],").unwrap_err();
    assert!(error.contains("a doc goes before a declaration"), "{error}");
}

#[test]
fn a_double_hash_is_a_comment() {
    let lowered = lowered("## Not a doc.\nDATA Shape WITH [circle],").unwrap();
    assert!(lowered.docs.declarations.is_empty());
}
