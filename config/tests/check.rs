//! The meta-schema checks itself, the Poentaro schema checks against it, and
//! a Poentaro score checks against that, with a message for each mistake.

use anyx_config::{META_SCHEMA, Schema};

const POENTARO: &str = include_str!("../examples/poentaro.schema.anyx");
const DEMO: &str = include_str!("../examples/demo.poentaro.anyx");

fn poentaro() -> Schema {
    Schema::parse(POENTARO).unwrap_or_else(|problems| panic!("{problems:?}"))
}

/// The messages for `source` as a Poentaro score.
fn messages(source: &str) -> Vec<String> {
    poentaro()
        .check(source)
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

/// The messages for `schema` as a schema.
fn schema_messages(schema: &str) -> Vec<String> {
    match Schema::parse(schema) {
        Ok(_) => Vec::new(),
        Err(problems) => problems
            .into_iter()
            .map(|problem| problem.message)
            .collect(),
    }
}

#[test]
fn the_meta_schema_checks_itself() {
    let meta = Schema::parse(META_SCHEMA).unwrap_or_else(|problems| panic!("{problems:?}"));
    assert!(meta.check(META_SCHEMA).is_empty());
    assert!(meta.check(POENTARO).is_empty());
}

#[test]
fn the_demo_score_checks() {
    assert_eq!(messages(DEMO), Vec::<String>::new());
}

#[test]
fn the_smallest_score_needs_only_parts_and_notes() {
    let source = r#"{ parts ["Melody" { notes }], score "1 2 3" }"#;
    assert_eq!(messages(source), Vec::<String>::new());
}

#[test]
fn mistakes_are_reported() {
    let cases = [
        (
            r#"{ parts ["Melody" { notes }] }"#,
            "missing the field `score (text)`",
        ),
        (
            r#"{ parts ["Melody" { notes }], score "1", composer "Jane" }"#,
            "no field `composer _` is left to fill",
        ),
        // A bare word is a constructor, never text: no Norway problem.
        (
            r#"{ title ⁽Demo, parts ["Melody" { notes }], score "1" }"#,
            "expected text in quotes, found the constructor `Demo`",
        ),
        // Without `⁽`, the word is part of the field's name.
        (
            r#"{ title Demo, parts ["Melody" { notes }], score "1" }"#,
            "no field `title Demo` is left to fill",
        ),
        (
            r#"{ parts ["Melody" { note }], score "1" }"#,
            "expected a `Part kind`: one of `notes`, `chords`, `percussion`, `follows (text)`, `lyrics for (text)`; found the constructor `note`",
        ),
        (
            r#"{ parts ["Melody" { notes, volume -5 percent }], score "1" }"#,
            "expected a whole number, 0 or more, found the number -5",
        ),
        (
            r#"{ parts ["Melody" { notes, octaves shifted by 1.5 }], score "1" }"#,
            "expected a whole number, found the number 1.5",
        ),
        (
            r#"{ styles { title { in ⁽comic sans } }, parts ["M" { notes }], score "1" }"#,
            "expected a `Font`: one of `serif`, `sans serif`, `monospace`; found the constructor `comic sans`",
        ),
        (
            r#"{ parts ["Melody" { notes }], sequence ["Verse" without "M"], score "1" }"#,
            "expected a list `[ ]`, found text",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(messages(source), [expected], "{source}");
    }
}

#[test]
fn schema_mistakes_are_reported() {
    let cases = [
        (
            "{ root ⁽Server, definitions [record (Server) [listens on (port)]] }",
            "no type `port` is defined",
        ),
        (
            "{ root ⁽Server, definitions [record (Server) [(port (natural)) defaults to ⁽port -1]] }",
            "expected a whole number, 0 or more, found the number -1",
        ),
        (
            "{ root ⁽Server, definitions [record (Server) [(port (natural)) defaults to ⁽size 1]] }",
            "a default is an entry of its field, `port (natural)`",
        ),
        (
            "{ root ⁽Server, definitions [record (Server) [port (natural), port (natural)]] }",
            "`port (natural)` is declared twice",
        ),
        (
            "{ root ⁽Server, definitions [record (Server) [], variant (Server) [a]] }",
            "`Server` is defined twice",
        ),
        (
            "{ root ⁽Server }",
            "missing the field `definitions (list of (Definition))`",
        ),
    ];
    for (schema, expected) in cases {
        assert_eq!(schema_messages(schema), [expected], "{schema}");
    }
}

/// Fields may share a name, as overloads do, when their types differ.
#[test]
fn fields_sharing_a_name_are_told_apart_by_type() {
    let schema = Schema::parse(
        "{ root ⁽Box, definitions [record (Box) [(width (natural)) is optional, (width (text)) is optional]] }",
    )
    .unwrap();
    assert!(schema.check(r#"{ width "auto", width 3 }"#).is_empty());
    assert!(schema.check(r#"{ width "auto" }"#).is_empty());
}
