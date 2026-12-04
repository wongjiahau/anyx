//! Records: `RECORD { ... }` is a type, its fields in order; `{ }` fills a
//! record type's fields in any order; `LET` takes a record apart.

use anyx_core::{
    kernel::{Declaration, Document, Term, TypeChecker},
    lowering::lower_document,
    parser::parse_document,
};

const DATA: &str = "
    DATA Case AS Type WITH [smart case AS Case, any case AS Case],
    DATA Hidden files AS Type WITH [hidden AS Hidden files, skip hidden AS Hidden files],
    DATA Vector of (length AS Natural) AS Type WITH [
        empty AS Vector of (zero),
        prepend length (length AS Natural) value (first AS Natural) tail (rest AS Vector of (length))
            AS Vector of (successor of (length)),
    ],
    RECORD Search AS Type WITH {
        (case AS Case) DEFAULT smart case,
        (hidden AS Hidden files) DEFAULT skip hidden,
        between (low AS Natural) and (high AS Natural) DEFAULT between (zero) and (zero),
        max depth (max depth AS Natural),
    },
    RECORD Sized list AS Type WITH {
        length (length AS Natural),
        items (items AS Vector of (length)),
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
    let source = "FUNCTION written AS Search IS { max depth (zero), (any case) },
         FUNCTION spelled out AS Search
           IS { (any case), (skip hidden), between 0 and 0, max depth 0 },";
    check(source).unwrap();
    assert_eq!(body(source, "written"), body(source, "spelled out"));
}

#[test]
fn a_field_s_type_can_name_an_earlier_field() {
    assert_eq!(
        check(
            "FUNCTION one item AS Sized list IS {
               items (prepend length (zero) value (zero) tail (empty)),
               length (successor of (zero)),
             },"
        ),
        Ok(())
    );
    assert!(
        check_error(
            "FUNCTION wrong AS Sized list IS { items (empty), length (successor of (zero)) },"
        )
        .contains("is expected")
    );
}

#[test]
fn a_value_must_give_every_field_without_a_default() {
    let error = check_error("FUNCTION wrong AS Search IS { (any case) },");
    assert!(
        error.contains("no entry for the field `max depth _`, which has no `DEFAULT`"),
        "{error}"
    );
    let error = check_error("FUNCTION wrong AS Search IS { max depth 1, depth 2 },");
    assert!(
        error.contains("an entry finds no field `depth _` left to fill"),
        "{error}"
    );
}

#[test]
fn a_default_is_checked_against_its_field() {
    let error = check_error("RECORD Pick AS Type WITH {(case AS Case) DEFAULT hidden},");
    assert!(error.contains("body of `Pick`"), "{error}");
}

#[test]
fn a_default_may_name_an_earlier_field() {
    let source = "RECORD Range WITH {from (low AS Natural), to (high AS Natural) DEFAULT to (low)},
         FUNCTION short AS Range IS { from 3 },
         FUNCTION spelled out AS Range IS { from 3, to 3 },";
    check(source).unwrap();
    assert_eq!(body(source, "short"), body(source, "spelled out"));
    // Its type is the field's, with the earlier fields as they are: `empty`
    // fits `Vector of (size)` only when the size is zero, so it is checked
    // against each record that leaves `items` out.
    let pair = "RECORD Pair AS Type WITH {
           length (size AS Natural),
           items (elements AS Vector of (size)) DEFAULT items (empty),
         },";
    check(&format!("{pair} FUNCTION none AS Pair IS {{ length 0 }},")).unwrap();
    let error = check_error(&format!("{pair} FUNCTION two AS Pair IS {{ length 2 }},"));
    assert!(
        error.contains("`DEFAULT` doesn't fit `Vector of 2`"),
        "{error}"
    );
}

#[test]
fn a_default_names_nothing_outside_its_record() {
    let error = check_error(
        "FUNCTION padded (n AS Natural) AS Natural
           IS ⁽LET r BE ({ } AS ⁽RECORD { size (s AS Natural) DEFAULT size (n) }) IN 0,",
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
    let error = check_error("RECORD Pair AS Type WITH {(first AS Case), (second AS Case)},");
    assert!(error.contains("two fields are `_`"), "{error}");
    let error =
        check_error("RECORD Pair AS Type WITH {width (a AS Natural), width (b AS Natural)},");
    assert!(error.contains("two fields are `width _`"), "{error}");
    // Parentheses tell a value from a field's words, so they may be the same.
    assert_eq!(
        check(
            "DATA Step WITH [next of (n AS Natural)],
             RECORD Pair WITH {next of (x AS Natural), (step AS Step)},
             FUNCTION both AS Pair IS { next of 1, (next of 2) },"
        ),
        Ok(())
    );
    assert_eq!(
        check("RECORD Pair AS Type WITH {first (x AS Natural), second (x AS Natural)},"),
        Err("duplicate binding of `x`".to_owned())
    );
}

#[test]
fn a_record_type_can_take_parameters() {
    let source = "RECORD Box of (item AS Type) WITH {content (content AS item)},
         FUNCTION boxed AS Box of (Natural) IS { content 0 },";
    check(source).unwrap();
    assert_eq!(body(source, "boxed"), Term::Fields(vec![Term::Natural(0)]));
}

#[test]
fn a_record_can_be_an_unnamed_field() {
    let source = "RECORD Span AS Type WITH {from (low AS Natural) to (high AS Natural)},
         RECORD Labelled AS Type WITH {(span AS Span), labelled (label AS Case)},
         FUNCTION nested AS Labelled IS { labelled (any case), ({ from 1 to 2 }) },
         FUNCTION in order AS Labelled IS { ({ from 1 to 2 }), labelled (any case) },";
    check(source).unwrap();
    assert_eq!(body(source, "nested"), body(source, "in order"));
}

#[test]
fn a_value_of_an_unnamed_field_is_written_in_parentheses_alone() {
    let error = check_error("FUNCTION wrong AS Search IS { max depth (zero), any case },");
    assert!(
        error.contains("a record entry is a field as written"),
        "{error}"
    );
}

#[test]
fn record_types_with_the_same_fields_are_one_type() {
    assert_eq!(
        check(
            "RECORD Size WITH {width (w AS Natural), height (h AS Natural)},
             RECORD Gap WITH {width (w AS Natural), height (h AS Natural)},
             FUNCTION same (size AS Size) AS Gap IS size,
             FUNCTION inline AS (RECORD { width (w AS Natural), height (h AS Natural) })
               IS { height 4, width 3 },"
        ),
        Ok(())
    );
}

#[test]
fn field_order_and_defaults_are_part_of_a_record_type() {
    let error = check_error(
        "RECORD Size WITH {width (w AS Natural), height (h AS Natural)},
         RECORD Flipped WITH {height (h AS Natural), width (w AS Natural)},
         FUNCTION same (size AS Size) AS Flipped IS size,",
    );
    assert!(error.contains("expected type"), "{error}");
    let error = check_error(
        "RECORD Loose WITH {width (w AS Natural)},
         RECORD Fixed WITH {width (w AS Natural) DEFAULT width 1},
         FUNCTION same (loose AS Loose) AS Fixed IS loose,",
    );
    assert!(error.contains("expected type"), "{error}");
}

#[test]
fn a_record_without_an_expected_type_has_the_fields_written() {
    let source = "FUNCTION area AS Natural
           IS ⁽LET { width (w), height (h) } BE { width 3, height 4 } IN h,";
    check(source).unwrap();
    assert_eq!(body(source, "area"), Term::Natural(4));
}

#[test]
fn let_takes_a_record_apart_in_its_type_s_order() {
    let source = "FUNCTION depth of (search AS Search) AS Natural
           IS ⁽LET { (case), (files), between (low) and (high), max depth (depth) }
              BE search IN depth,
         FUNCTION low of (search AS Search) AS Natural
           IS ⁽LET { (case), (files), between (low) and (high), ETC } BE search IN low,
         FUNCTION three AS Natural IS depth of { max depth 3 },
         FUNCTION one AS Natural IS low of { between 1 and 2, max depth 3 },";
    check(source).unwrap();
    assert_eq!(body(source, "three"), Term::Natural(3));
    assert_eq!(body(source, "one"), Term::Natural(1));
}

#[test]
fn a_pattern_without_etc_writes_every_field() {
    let error = check_error(
        "FUNCTION case of (search AS Search) AS Case IS ⁽LET { (case) } BE search IN case,",
    );
    assert!(
        error.contains("leaves out the field `_`: write it, or end the pattern with `ETC`"),
        "{error}"
    );
    let error = check_error(
        "FUNCTION depth of (search AS Search) AS Natural
           IS ⁽LET { max depth (depth), (case), ETC } BE search IN depth,",
    );
    assert!(
        error.contains("the field `_` is no field of the record after those before it"),
        "{error}"
    );
    assert!(
        check("FUNCTION f (search AS Search) AS Natural IS ⁽LET { ETC, (case) } BE search IN 0,")
            .unwrap_err()
            .contains("`ETC` goes last")
    );
}

#[test]
fn a_let_whose_pattern_can_fail_is_refused() {
    let error = check_error(
        "FUNCTION f (search AS Search) AS Natural IS ⁽LET { (smart case), ETC } BE search IN 0,",
    );
    assert!(error.contains("not exhaustive"), "{error}");
    assert!(error.contains("{ (any case),"), "{error}");
}

#[test]
fn a_match_covers_a_record_field_by_field() {
    assert_eq!(
        check(
            "FUNCTION f (search AS Search) AS Natural IS (MATCH search WITH [
               WHEN { (smart case), ETC } THEN 1,
               WHEN { (any case), ETC } THEN 2,
             ]),"
        ),
        Ok(())
    );
    let error = check_error(
        "FUNCTION f (search AS Search) AS Natural IS (MATCH search WITH [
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
    let error = check_error("RECORD Packed WITH {(item AS Type)},");
    assert!(error.contains("body of `Packed`"), "{error}");
    assert_eq!(
        check("RECORD Packed AS Kind WITH {(item AS Type)},"),
        Ok(())
    );
    let error = check_error("RECORD Huge AS Kind WITH {(universe AS Kind)},");
    assert!(
        error.contains("`Kind` is only allowed as a declaration result"),
        "{error}"
    );
}

#[test]
fn a_data_type_is_strictly_positive_through_a_record() {
    let error = check_error(
        "DATA Bad WITH [bad (f AS ⁽RECORD { apply (g AS ⁽(bad AS Bad) TO Natural) })],",
    );
    assert!(error.contains("Bad"), "{error}");
    assert_eq!(
        check(
            "DATA Tree WITH [leaf, node (children AS ⁽RECORD { left (l AS Tree), right (r AS Tree) })],"
        ),
        Ok(())
    );
}

#[test]
fn fields_sharing_a_name_are_told_apart_by_type_and_order() {
    let source = "RECORD Size WITH {width (w AS Natural), width (label AS Text)},
         FUNCTION written AS Size IS { width \"wide\", width 3 },
         FUNCTION in order AS Size IS { width 3, width \"wide\" },
         FUNCTION label of (size AS Size) AS Text
           IS ⁽LET { width (w), width (label) } BE size IN label,
         FUNCTION label AS Text IS label of (written),";
    check(source).unwrap();
    assert_eq!(body(source, "written"), body(source, "in order"));
    assert_eq!(body(source, "label"), Term::Text("wide".to_owned()));
}

#[test]
fn a_failed_field_candidate_discards_its_overload_choices() {
    let source = "DATA Colour WITH [red, green],
         DATA Light WITH [red, amber],
         RECORD Pair WITH {
           from (colour AS Colour) to (number AS Natural),
           from (light AS Light) to (text AS Text),
         },
         FUNCTION written AS Pair IS { from (red) to \"stop\", from (green) to 3 },
         FUNCTION in order AS Pair IS { from (green) to 3, from (red) to \"stop\" },";
    assert_eq!(body(source, "written"), body(source, "in order"));
}

#[test]
fn a_field_without_words_can_have_several_slots() {
    let source = "DATA Flag WITH [on, off],
         RECORD Pair WITH {(x AS Flag) (y AS Flag)},
         FUNCTION both AS Pair IS { (on) (off) },
         FUNCTION second AS Flag IS ⁽LET { (a) (b) } BE both IN b,
         FUNCTION spelled out AS Flag IS off,";
    check(source).unwrap();
    assert_eq!(body(source, "second"), body(source, "spelled out"));
}

/// A default whose type names the fields before it is checked against each
/// record that leaves its field out: `obviously` fits only when the
/// condition works out to `true` for that record's values.
#[test]
fn a_dependent_default_is_checked_where_it_is_used() {
    let schema = r#"
        DATA (condition AS Boolean) holds AS Type WITH [obviously AS (true) holds],
        RECORD Part WITH {
            name (name AS Text),
            follows (target AS Text),
            (checked AS ((name) is the same text as (target)) holds) DEFAULT obviously,
        },"#;
    check(&format!(
        r#"{schema}
        FUNCTION fine AS Part IS {{ name "S", follows "S" }},"#
    ))
    .unwrap();
    assert_eq!(
        check_error(&format!(
            r#"{schema}
            FUNCTION wrong AS Part IS {{ name "S", follows "A" }},"#
        )),
        "body of `wrong`: the field `_` is left out, and its `DEFAULT` doesn't fit `(false) holds`"
    );
    // With values not known yet, the condition can't be worked out.
    assert!(
        check(&format!(
            r#"{schema}
            FUNCTION any (name AS Text) AS Part IS {{ name (name), follows "S" }},"#
        ))
        .is_err()
    );
    // A default whose type names no field before it is still checked once.
    assert!(check(r#"RECORD Port WITH { number (number AS Natural) DEFAULT "eighty" },"#).is_err());
}

/// A constraint that lists its problems: each is the message, and an empty
/// list, written either way, has none.
#[test]
fn a_dependent_default_reports_the_problems_its_type_lists() {
    let schema = r#"
        DATA Problem WITH [(name AS Text) is not known],
        DATA (problems AS List of (Problem)) are none WITH [obviously AS ([]) are none],
        FUNCTION problems with (name AS Text) AS List of (Problem)
          IS ⁽MATCH (name) is the same text as "S" WITH [
            WHEN true THEN empty list of (Problem),
            WHEN false THEN [(name) is not known],
          ],
        RECORD Part WITH {
            follows (target AS Text),
            (checked AS (problems with (target)) are none) DEFAULT obviously,
        },"#;
    check(&format!(
        r#"{schema}
        FUNCTION fine AS Part IS {{ follows "S" }},"#
    ))
    .unwrap();
    assert_eq!(
        check_error(&format!(
            r#"{schema}
            FUNCTION wrong AS Part IS {{ follows "A" }},"#
        )),
        r#"body of `wrong`: "A" is not known"#
    );
}
