//! A Poentaro score checks against its schema, an anyx core document whose
//! `ROOT` names the type a score holds, and each mistake is reported.

use anyx_config::Schema;

const POENTARO: &str = include_str!("../examples/poentaro.schema.anyx");
const DEMO: &str = include_str!("../examples/demo.poentaro.anyx");

fn poentaro() -> Schema {
    Schema::single("poentaro.schema.anyx", POENTARO).unwrap()
}

/// The messages for `source` as a Poentaro score, each with where it is.
fn messages(source: &str) -> Vec<String> {
    poentaro()
        .check(source)
        .into_iter()
        .map(|problem| problem.render("score.anyx", source))
        .collect()
}

#[test]
fn the_demo_score_checks() {
    assert_eq!(messages(DEMO), Vec::<String>::new());
}

#[test]
fn the_smallest_score_needs_only_parts_and_notes() {
    assert_eq!(
        messages(r#"{ parts ["Melody" (notes)], score "1 2 3" }"#),
        Vec::<String>::new()
    );
}

#[test]
fn a_left_out_field_takes_its_default() {
    let value = poentaro()
        .value(r#"{ parts ["Melody" (notes)], score "1" }"#)
        .unwrap();
    // The layout's defaults: 4 measures per system, rows 24 pixels high.
    let written = format!("{value:?}");
    assert!(
        written.contains("Fields([Natural(4), Natural(24)"),
        "{written}"
    );
}

#[test]
fn mistakes_are_reported() {
    let cases = [
        (
            r#"{ parts ["Melody" (notes)] }"#,
            "score.anyx:1:1: the record has no entry for the field `score _`, which has no `DEFAULT`",
        ),
        (
            r#"{ parts ["Melody" (notes)], score "1", composer "Jane" }"#,
            "score.anyx:1:1: an entry finds no field `composer _` left to fill: the other entries fill them, or none takes its type",
        ),
        // A bare word is a constructor, never text: no Norway problem.
        (
            r#"{ title ⁽Demo, parts ["Melody" (notes)], score "1" }"#,
            "score.anyx:1:10: unknown name `Demo`",
        ),
        (
            r#"{ styles [(title) styled [in ⁽comic sans]], parts ["M" (notes)], score "1" }"#,
            "score.anyx:1:31: unknown name `comic sans`",
        ),
        (
            r#"{ parts ["Melody" (notes) with [volume -5 percent]], score "1" }"#,
            "score.anyx:1:1: expression does not have the expected type",
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(messages(source), [expected], "{source}");
    }
}

/// A config file holds values: it can't call a function, even one the
/// schema or the prelude declares.
#[test]
fn a_config_file_calls_no_function() {
    assert_eq!(
        messages(
            r#"{ parts ["M" (notes)], score "1", layout { at most (2 * 3) measures per system } }"#
        ),
        [
            "score.anyx:1:1: a config file holds values only, constructors and literals, so it can't use the function `_ * _`"
        ]
    );
    let schema = Schema::single(
        "server.anyx",
        "ROOT Server,
         RECORD Server WITH [listens on (port AS Natural)],
         FUNCTION default port AS Natural IS 8080,",
    )
    .unwrap();
    assert_eq!(schema.check("{ listens on (default port) }").len(), 1);
    assert!(schema.check("{ listens on 8080 }").is_empty());
}

#[test]
fn a_schema_has_one_root() {
    let none = Schema::single("none.anyx", "RECORD Server WITH [port (port AS Natural)],");
    assert_eq!(
        none.err().unwrap(),
        "none.anyx: no `ROOT` says what a config file holds, as `ROOT Score`"
    );
    let two = Schema::single(
        "two.anyx",
        "ROOT Server, ROOT Server, RECORD Server WITH [port (port AS Natural)],",
    );
    assert_eq!(
        two.err().unwrap(),
        "two.anyx:1:14: a document has one `ROOT`"
    );
}
