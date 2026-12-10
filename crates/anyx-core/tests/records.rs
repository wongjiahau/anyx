//! Records: `RECORD { ... }` is a type, its fields in order; `{ }` fills a
//! record type's fields in any order; `LET` takes a record apart.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const DATA: &str = "
    DATA Case : Type WITH [smart case : Case, any case : Case],
    DATA Hidden files : Type WITH [hidden : Hidden files, skip hidden : Hidden files],
    DATA Vector of (length : Natural) : Type WITH [
        empty : Vector of (zero),
        prepend length (length : Natural) value (first : Natural) tail (rest : Vector of (length))
            : Vector of (successor of (length)),
    ],
    RECORD Search : Type WITH {
        (case : Case = smart case),
        (hidden : Hidden files = skip hidden),
        between (low : Natural = zero) and (high : Natural = zero),
        max depth (max depth : Natural),
    },
    RECORD Sized list : Type WITH {
        length (length : Natural),
        items (items : Vector of (length)),
    },";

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

fn check_error(source: &str) -> String {
    check(source).expect_err("expected an error")
}

/// The normal form of the body of the function `name`.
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
fn a_value_fills_its_fields_in_the_type_s_order_and_defaults_the_rest() {
    let source = "FUNCTION written : Search = { max depth (zero), (any case) },
         FUNCTION spelled out : Search
           = { (any case), (skip hidden), between 0 and 0, max depth 0 },";
    check(source).unwrap();
    assert_eq!(body(source, "written"), body(source, "spelled out"));
}

#[test]
fn a_field_s_type_can_name_an_earlier_field() {
    assert_eq!(
        check(
            "FUNCTION one item : Sized list = {
               items (prepend length (zero) value (zero) tail (empty)),
               length (successor of (zero)),
             },"
        ),
        Ok(())
    );
    assert!(
        check_error(
            "FUNCTION wrong : Sized list = { items (empty), length (successor of (zero)) },"
        )
        .contains("is expected")
    );
}

#[test]
fn a_value_must_give_every_field_without_a_default() {
    let error = check_error("FUNCTION wrong : Search = { (any case) },");
    assert!(
        error.contains("no entry for the field `max depth _`, which has no default"),
        "{error}"
    );
    let error = check_error("FUNCTION wrong : Search = { max depth 1, depth 2 },");
    assert!(
        error.contains("an entry finds no field `depth _` left to fill"),
        "{error}"
    );
}

#[test]
fn a_default_is_checked_against_its_field() {
    let error = check_error("RECORD Pick : Type WITH {(case : Case = hidden)},");
    assert!(error.contains("body of `Pick`"), "{error}");
}

/// A value writes a whole field or leaves it out, so either every slot of
/// a field has a default or none does.
#[test]
fn every_slot_of_a_field_has_a_default_or_none_does() {
    let source = "RECORD Range WITH {between (low : Natural = 1) and (high : Natural = 2)},
         FUNCTION short : Range = { },
         FUNCTION spelled out : Range = { between 1 and 2 },";
    check(source).unwrap();
    assert_eq!(body(source, "short"), body(source, "spelled out"));
    let error =
        check_error("RECORD Range WITH {between (low : Natural = 1) and (high : Natural)},");
    assert!(
        error.contains(
            "`high` needs a default too: either every slot of a field has one, or none does"
        ),
        "{error}"
    );
}

#[test]
fn only_a_field_slot_has_a_default() {
    let error = check_error("FUNCTION double (n : Natural = 2) : Natural = n,");
    assert!(
        error.contains("only a record field's slot has a default"),
        "{error}"
    );
}

/// A one-slot field may leave out its binder, which is then the field's
/// words without the slot, wherever the slot stands.
#[test]
fn a_one_slot_field_is_bound_by_its_words() {
    let source = "RECORD Layout WITH {
           (Natural = 2) resting parts,
           at most (Natural = resting parts) per system,
           title (Text),
         },
         FUNCTION short : Layout = { title \"x\" },
         FUNCTION spelled out : Layout
           = { 2 resting parts, at most 2 per system, title \"x\" },";
    check(source).unwrap();
    assert_eq!(body(source, "short"), body(source, "spelled out"));
}

#[test]
fn only_a_one_slot_field_leaves_out_its_binder() {
    let error = check_error("RECORD Range WITH {between (Natural) and (high : Natural)},");
    assert!(
        error.contains("only a record field of one slot may leave out its binder"),
        "{error}"
    );
    let error = check_error("FUNCTION double (Natural) : Natural = 2,");
    assert!(
        error.contains("only a record field of one slot may leave out its binder"),
        "{error}"
    );
}

#[test]
fn a_default_may_name_an_earlier_field() {
    let source = "RECORD Range WITH {from (low : Natural), to (high : Natural = low)},
         FUNCTION short : Range = { from 3 },
         FUNCTION spelled out : Range = { from 3, to 3 },";
    check(source).unwrap();
    assert_eq!(body(source, "short"), body(source, "spelled out"));
    // Its type is the field's, with the earlier fields as they are: `empty`
    // fits `Vector of (size)` only when the size is zero, so it is checked
    // against each record that leaves `items` out.
    let pair = "RECORD Pair : Type WITH {
           length (size : Natural),
           items (elements : Vector of (size) = empty),
         },";
    check(&format!("{pair} FUNCTION none : Pair = {{ length 0 }},")).unwrap();
    let error = check_error(&format!("{pair} FUNCTION two : Pair = {{ length 2 }},"));
    assert!(
        error.contains("default doesn't fit `Vector of 2`"),
        "{error}"
    );
}

#[test]
fn a_default_names_nothing_outside_its_record() {
    let error = check_error(
        "FUNCTION padded (n : Natural) : Natural
           = ⁽LET r BE ({ } : ⁽RECORD { size (s : Natural = n) }) IN 0,",
    );
    assert!(
        error.contains("can name only the fields before it"),
        "{error}"
    );
}

#[test]
fn an_entry_finds_one_field_only() {
    // A field written as its value alone is named `_`; fields may share a
    // name, as overloads do, when their types tell them apart.
    let error = check_error("RECORD Pair : Type WITH {(first : Case), (second : Case)},");
    assert!(error.contains("two fields are `_`"), "{error}");
    let error = check_error("RECORD Pair : Type WITH {width (a : Natural), width (b : Natural)},");
    assert!(error.contains("two fields are `width _`"), "{error}");
    // Parentheses tell a value from a field's words, so they may be the same.
    assert_eq!(
        check(
            "DATA Step WITH [next of (n : Natural)],
             RECORD Pair WITH {next of (x : Natural), (step : Step)},
             FUNCTION both : Pair = { next of 1, (next of 2) },"
        ),
        Ok(())
    );
    assert_eq!(
        check("RECORD Pair : Type WITH {first (x : Natural), second (x : Natural)},"),
        Err("duplicate binding of `x`".to_owned())
    );
}

#[test]
fn a_record_type_can_take_parameters() {
    let source = "RECORD Box of (item : Type) WITH {content (content : item)},
         FUNCTION boxed : Box of (Natural) = { content 0 },";
    check(source).unwrap();
    assert_eq!(body(source, "boxed"), Term::Fields(vec![Term::Natural(0)]));
}

#[test]
fn a_record_can_be_an_unnamed_field() {
    let source = "RECORD Span : Type WITH {from (low : Natural) to (high : Natural)},
         RECORD Labelled : Type WITH {(span : Span), labelled (label : Case)},
         FUNCTION nested : Labelled = { labelled (any case), ({ from 1 to 2 }) },
         FUNCTION in order : Labelled = { ({ from 1 to 2 }), labelled (any case) },";
    check(source).unwrap();
    assert_eq!(body(source, "nested"), body(source, "in order"));
}

#[test]
fn a_value_of_an_unnamed_field_is_written_in_parentheses_alone() {
    let error = check_error("FUNCTION wrong : Search = { max depth (zero), any case },");
    assert!(
        error.contains("a record entry is a field as written"),
        "{error}"
    );
}

#[test]
fn record_types_with_the_same_fields_are_one_type() {
    assert_eq!(
        check(
            "RECORD Size WITH {width (w : Natural), height (h : Natural)},
             RECORD Gap WITH {width (w : Natural), height (h : Natural)},
             FUNCTION same (size : Size) : Gap = size,
             FUNCTION inline : (RECORD { width (w : Natural), height (h : Natural) })
               = { height 4, width 3 },"
        ),
        Ok(())
    );
}

#[test]
fn field_order_and_defaults_are_part_of_a_record_type() {
    let error = check_error(
        "RECORD Size WITH {width (w : Natural), height (h : Natural)},
         RECORD Flipped WITH {height (h : Natural), width (w : Natural)},
         FUNCTION same (size : Size) : Flipped = size,",
    );
    assert!(error.contains("expected type"), "{error}");
    let error = check_error(
        "RECORD Loose WITH {width (w : Natural)},
         RECORD Fixed WITH {width (w : Natural = 1)},
         FUNCTION same (loose : Loose) : Fixed = loose,",
    );
    assert!(error.contains("expected type"), "{error}");
}

#[test]
fn a_record_without_an_expected_type_has_the_fields_written() {
    let source = "FUNCTION area : Natural
           = ⁽LET { width (w), height (h) } BE { width 3, height 4 } IN h,";
    check(source).unwrap();
    assert_eq!(body(source, "area"), Term::Natural(4));
}

#[test]
fn let_takes_a_record_apart_in_its_type_s_order() {
    let source = "FUNCTION depth of (search : Search) : Natural
           = ⁽LET { (case), (files), between (low) and (high), max depth (depth) }
              BE search IN depth,
         FUNCTION low of (search : Search) : Natural
           = ⁽LET { (case), (files), between (low) and (high), ETC } BE search IN low,
         FUNCTION three : Natural = depth of { max depth 3 },
         FUNCTION one : Natural = low of { between 1 and 2, max depth 3 },";
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
    assert_eq!(body(source, "one"), Term::Natural(1));
}

#[test]
fn a_pattern_without_etc_writes_every_field() {
    let error = check_error(
        "FUNCTION case of (search : Search) : Case = ⁽LET { (case) } BE search IN case,",
    );
    assert!(
        error.contains("leaves out the field `_`: write it, or end the pattern with `ETC`"),
        "{error}"
    );
    let error = check_error(
        "FUNCTION depth of (search : Search) : Natural
           = ⁽LET { max depth (depth), (case), ETC } BE search IN depth,",
    );
    assert!(
        error.contains("the field `_` is no field of the record after those before it"),
        "{error}"
    );
    assert!(
        check("FUNCTION f (search : Search) : Natural = ⁽LET { ETC, (case) } BE search IN 0,")
            .unwrap_err()
            .contains("`ETC` goes last")
    );
}

#[test]
fn a_let_whose_pattern_can_fail_is_refused() {
    let error = check_error(
        "FUNCTION f (search : Search) : Natural = ⁽LET { (smart case), ETC } BE search IN 0,",
    );
    assert!(error.contains("not exhaustive"), "{error}");
    assert!(error.contains("{ (any case),"), "{error}");
}

#[test]
fn a_match_covers_a_record_field_by_field() {
    assert_eq!(
        check(
            "FUNCTION f (search : Search) : Natural = (MATCH search WITH [
               WHEN { (smart case), ETC } THEN 1,
               WHEN { (any case), ETC } THEN 2,
             ]),"
        ),
        Ok(())
    );
    let error = check_error(
        "FUNCTION f (search : Search) : Natural = (MATCH search WITH [
           WHEN { (smart case), (hidden), ETC } THEN 1,
           WHEN { (any case), ETC } THEN 2,
         ]),",
    );
    assert!(
        error.contains("missing case: { (smart case), (skip hidden),"),
        "{error}"
    );
}

#[test]
fn a_record_holding_a_type_is_a_kind() {
    let error = check_error("RECORD Packed WITH {(item : Type)},");
    assert!(error.contains("body of `Packed`"), "{error}");
    assert_eq!(check("RECORD Packed : Kind WITH {(item : Type)},"), Ok(()));
    let error = check_error("RECORD Huge : Kind WITH {(universe : Kind)},");
    assert!(
        error.contains("`Kind` is only allowed as a declaration result"),
        "{error}"
    );
}

#[test]
fn a_data_type_is_strictly_positive_through_a_record() {
    let error =
        check_error("DATA Bad WITH [bad (f : ⁽RECORD { apply (g : ⁽(bad : Bad) -> Natural) })],");
    assert!(error.contains("Bad"), "{error}");
    assert_eq!(
        check(
            "DATA Tree WITH [leaf, node (children : ⁽RECORD { left (l : Tree), right (r : Tree) })],"
        ),
        Ok(())
    );
}

#[test]
fn fields_sharing_a_name_are_told_apart_by_type_and_order() {
    let source = "RECORD Size WITH {width (w : Natural), width (label : Text)},
         FUNCTION written : Size = { width \"wide\", width 3 },
         FUNCTION in order : Size = { width 3, width \"wide\" },
         FUNCTION label of (size : Size) : Text
           = ⁽LET { width (w), width (label) } BE size IN label,
         FUNCTION label : Text = label of (written),";
    check(source).unwrap();
    assert_eq!(body(source, "written"), body(source, "in order"));
    assert_eq!(body(source, "label"), Term::Text("wide".to_owned()));
}

#[test]
fn a_failed_field_candidate_discards_its_overload_choices() {
    let source = "DATA Colour WITH [red, green],
         DATA Light WITH [red, amber],
         RECORD Pair WITH {
           from (colour : Colour) to (number : Natural),
           from (light : Light) to (text : Text),
         },
         FUNCTION written : Pair = { from (red) to \"stop\", from (green) to 3 },
         FUNCTION in order : Pair = { from (green) to 3, from (red) to \"stop\" },";
    assert_eq!(body(source, "written"), body(source, "in order"));
}

#[test]
fn a_field_without_words_can_have_several_slots() {
    let source = "DATA Flag WITH [on, off],
         RECORD Pair WITH {(x : Flag) (y : Flag)},
         FUNCTION both : Pair = { (on) (off) },
         FUNCTION second : Flag = ⁽LET { (a) (b) } BE both IN b,
         FUNCTION spelled out : Flag = off,";
    check(source).unwrap();
    assert_eq!(body(source, "second"), body(source, "spelled out"));
}

/// A default whose type names the fields before it is checked against each
/// record that leaves its field out: `obviously` fits only when the
/// condition works out to `true` for that record's values.
#[test]
fn a_dependent_default_is_checked_where_it_is_used() {
    let schema = r#"
        DATA (condition : Boolean) holds : Type WITH [obviously : (true) holds],
        RECORD Part WITH {
            name (name : Text),
            follows (target : Text),
            (checked : ((name) = (target)) holds = obviously),
        },"#;
    check(&format!(
        r#"{schema}
        FUNCTION fine : Part = {{ name "S", follows "S" }},"#
    ))
    .unwrap();
    assert_eq!(
        check_error(&format!(
            r#"{schema}
            FUNCTION wrong : Part = {{ name "S", follows "A" }},"#
        )),
        "body of `wrong`: the field `_` is left out, and its default doesn't fit `(false) holds`"
    );
    // With values not known yet, the condition can't be worked out.
    assert!(
        check(&format!(
            r#"{schema}
            FUNCTION any (name : Text) : Part = {{ name (name), follows "S" }},"#
        ))
        .is_err()
    );
    // A default whose type names no field before it is still checked once.
    assert!(check(r#"RECORD Port WITH { number (number : Natural = "eighty") },"#).is_err());
}

/// A constraint that lists its problems: each is the message, and an empty
/// list, written either way, has none.
#[test]
fn a_dependent_default_reports_the_problems_its_type_lists() {
    let schema = r#"
        DATA Problem WITH [(name : Text) is not known],
        DATA (problems : List of (Problem)) are none WITH [obviously : ([]) are none],
        FUNCTION problems with (name : Text) : List of (Problem)
          = ⁽MATCH (name) = "S" WITH [
            WHEN true THEN empty list of (Problem),
            WHEN false THEN [(name) is not known],
          ],
        RECORD Part WITH {
            follows (target : Text),
            (checked : (problems with (target)) are none = obviously),
        },"#;
    check(&format!(
        r#"{schema}
        FUNCTION fine : Part = {{ follows "S" }},"#
    ))
    .unwrap();
    assert_eq!(
        check_error(&format!(
            r#"{schema}
            FUNCTION wrong : Part = {{ follows "A" }},"#
        )),
        r#"body of `wrong`: "A" is not known"#
    );
}

/// A field's default may be a record itself, `{}` filled with that record's
/// own defaults, and a field left out takes it.
#[test]
fn a_default_may_be_a_record() {
    check(
        "RECORD Options WITH { search (search : Search = { max depth 3 }) },
         FUNCTION options : Options = {},",
    )
    .unwrap();
    assert!(
        check(
            "RECORD Options WITH { search (search : Search = { max depth (any case) }) },
             FUNCTION options : Options = {},",
        )
        .is_err()
    );
}

/// A function that takes its record apart and calls itself on a field
/// computes on a record value, as on a constructor.
#[test]
fn a_call_on_a_record_computes() {
    let source = "RECORD Outer WITH { inner (inner : Search = { max depth 3 }) },
         FUNCTION depth in (search : Search) : Natural
           = ⁽LET { max depth (depth), ETC } BE search IN depth,
         FUNCTION depth in (outer : Outer) : Natural
           = ⁽LET { inner (inner) } BE outer IN depth in (inner),
         FUNCTION outer : Outer = {},
         FUNCTION three : Natural = depth in (outer),";
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
}

/// A field's pattern written as a name alone binds it, unless the name is
/// a constructor's: then it matches that constructor, which the error says.
#[test]
fn a_binder_spelled_like_a_constructor_is_reported_as_one() {
    let source = |binder: &str| {
        format!(
            "DATA Part kind WITH [notes, chords],
             RECORD Style WITH {{ size (size : Natural) }},
             RECORD Styles WITH {{ notes (notes style : Style), chords (chords style : Style) }},
             FUNCTION size of notes in (styles : Styles) : Natural
               = (MATCH styles WITH [WHEN {{ notes ({binder}), ETC }} THEN 0]),"
        )
    };
    assert_eq!(check(&source("notes style")), Ok(()));
    let error = check_error(&source("notes"));
    assert!(
        error.contains("`notes` is a constructor of another type"),
        "{error}"
    );
}
