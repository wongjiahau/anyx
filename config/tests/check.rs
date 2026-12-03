//! A Poentaro score checks against its schema, an anyx core document whose
//! `ROOT` names the type a score holds, and each mistake is reported.

use anyx_config::Schema;

const POENTARO: &str = include_str!("../examples/poentaro.schema.anyx");
const DEMO: &str = include_str!("../examples/demo.poentaro.anyx");

/// Runs `test` on a large stack: the evaluator recurses once per list
/// cell, and once per unit of a number it counts down, as `volume 80
/// percent` is checked to be at most 100.
fn deep(test: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(test)
        .unwrap()
        .join()
        .unwrap();
}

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
    deep(|| {
        assert_eq!(messages(DEMO), Vec::<String>::new());
    });
}

#[test]
fn the_smallest_score_needs_nothing() {
    deep(|| {
        assert_eq!(messages("{}"), Vec::<String>::new());
    });
}

/// The parts of Poentaro's example `ba-gen-liu-zhu.poentaro`, as anyx config.
#[test]
fn a_score_from_poentaro_reads_as_config() {
    deep(|| {
        let source = r#"{
            metadata [title "Example"],
            parts [
                "Soprano 1" as "S1" (notes),
                "Soprano 2" as "S2" (follow "S1"),
                "Alto 1" as "A1" (notes),
                "Alto 2" as "A2" (follow "A1"),
                "Tenor" as "T" (notes),
            ],
            score """
                bpm=90 key=F4 time=3/4 label="A"
                [S1] 3 3 2_1_
            """,
        }"#;
        assert_eq!(messages(source), Vec::<String>::new());
    });
}

#[test]
fn a_left_out_field_takes_its_default() {
    deep(|| {
        let value = poentaro().value(r#"{ score "1" }"#).unwrap();
        // No metadata, parts, sequence, presets or leftovers: each an empty list.
        let written = format!("{value:?}");
        assert!(
            written.starts_with("Fields([List([]), List([]), List([]), List([])"),
            "{written}"
        );
    });
}

#[test]
fn mistakes_are_reported() {
    deep(|| {
        let cases = [
            (
                r#"{ score "1", composer "Jane" }"#,
                "score.anyx:1:1: an entry finds no field `composer _` left to fill: the other entries fill them, or none takes its type",
            ),
            // A bare word is a constructor, never text: no Norway problem.
            (
                r#"{ metadata [title ⁽Demo] }"#,
                "score.anyx:1:20: unknown name `Demo`",
            ),
            (
                r#"{ metadata [lyrics style [font family comic sans]] }"#,
                "score.anyx:1:27: unknown name `font family comic sans`",
            ),
            (
                r#"{ parts ["Melody" (notes) with [volume -5 percent]] }"#,
                "score.anyx:1:1: expression does not have the expected type",
            ),
        ];
        for (source, expected) in cases {
            assert_eq!(messages(source), [expected], "{source}");
        }
    });
}

/// A config file holds values: it can't call a function, even one the
/// schema or the prelude declares.
#[test]
fn a_config_file_calls_no_function() {
    deep(|| {
        assert_eq!(
            messages(r#"{ metadata [max measures per system (2 * 3)] }"#),
            [
                "score.anyx:1:1: a config file holds values only, constructors and literals, so it can't use the function `_ * _`"
            ]
        );
        let schema = Schema::single(
            "server.anyx",
            "ROOT Server,
             RECORD Server WITH {listens on (port AS Natural)},
             FUNCTION default port AS Natural IS 8080,",
        )
        .unwrap();
        assert_eq!(schema.check("{ listens on (default port) }").len(), 1);
        assert!(schema.check("{ listens on 8080 }").is_empty());
    });
}

#[test]
fn a_schema_has_one_root() {
    deep(|| {
        let none = Schema::single("none.anyx", "RECORD Server WITH {port (port AS Natural)},");
        assert_eq!(
            none.err().unwrap(),
            "none.anyx: no `ROOT` says what a config file holds, as `ROOT Score`"
        );
        let two = Schema::single(
            "two.anyx",
            "ROOT Server, ROOT Server, RECORD Server WITH {port (port AS Natural)},",
        );
        assert_eq!(
            two.err().unwrap(),
            "two.anyx:1:14: a document has one `ROOT`"
        );
    });
}

/// The schema's hidden field: every part the score names is one of its
/// parts, by display name or abbreviation, and no volume is over 100. Each
/// problem is reported as the schema writes it.
#[test]
fn a_score_names_only_its_own_parts() {
    deep(|| {
        let parts = r#"parts ["Soprano" as "S" (notes), "Alto" (follow "S")]"#;
        let fine = [
            format!(r#"{{ {parts}, sequence [play "Verse" without ["Alto"]] }}"#),
            format!(r#"{{ {parts}, sequence [play "Verse" with lines ["S" line 2]] }}"#),
            format!(r#"{{ {parts}, presets [preset "Sopranos" with [soloed parts ["S"]]] }}"#),
        ];
        for source in fine {
            assert_eq!(messages(&source), Vec::<String>::new(), "{source}");
        }
        let at = |message: &str| format!("score.anyx:1:1: {message}");
        let wrong = [
            (
                format!(r#"{{ {parts}, sequence [play "Verse" without ["X", "Y"]] }}"#),
                vec![at(r#""X" is not a part"#), at(r#""Y" is not a part"#)],
            ),
            (
                format!(r#"{{ {parts}, sequence [play "Verse" with lines ["X" line 2]] }}"#),
                vec![at(r#""X" is not a part"#)],
            ),
            (
                format!(r#"{{ {parts}, presets [preset "Basses" with [visible parts ["B"]]] }}"#),
                vec![at(r#""B" is not a part"#)],
            ),
            (
                r#"{ parts ["Alto" (follow "S")] }"#.to_owned(),
                vec![at(r#""S" is not a part"#)],
            ),
            (
                r#"{ parts ["Words" (lyrics ["S"])] }"#.to_owned(),
                vec![at(r#""S" is not a part"#)],
            ),
            (
                r#"{ parts ["Loud" (notes) with [volume 101 percent]] }"#.to_owned(),
                vec![at("volume 101 percent is over 100 percent")],
            ),
        ];
        for (source, expected) in wrong {
            assert_eq!(messages(&source), expected, "{source}");
        }
    });
}
