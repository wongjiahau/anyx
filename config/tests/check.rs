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
fn the_smallest_score_needs_nothing() {
    assert_eq!(messages("{}"), Vec::<String>::new());
}

/// The parts of Poentaro's example `ba-gen-liu-zhu.poentaro`, as anyx config.
#[test]
fn a_score_from_poentaro_reads_as_config() {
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
}

#[test]
fn a_left_out_field_takes_its_default() {
    let value = poentaro().value(r#"{ score "1" }"#).unwrap();
    // No metadata, parts, sequence, presets or leftovers: each an empty list.
    let written = format!("{value:?}");
    assert!(
        written.starts_with("Fields([List([]), List([]), List([]), List([])"),
        "{written}"
    );
}

#[test]
fn mistakes_are_reported() {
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
            r#"{ metadata [lyrics style [(comic sans) font family]] }"#,
            "score.anyx:1:28: unknown name `comic sans`",
        ),
        (
            r#"{ parts ["Melody" (notes) with [volume -5 percent]] }"#,
            "score.anyx:1:40: `-5` is `Integer`, where `Natural` is expected",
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
        messages(r#"{ metadata [max measures per system (2 * 3)] }"#),
        [
            "score.anyx:1:1: a config file holds values only, constructors and literals, so it can't use the function `_ * _`"
        ]
    );
    let schema = Schema::single(
        "server.anyx",
        "ROOT Server,
         RECORD Server WITH {listens on (port : Natural)},
         FUNCTION default port : Natural = 8080,",
    )
    .unwrap();
    assert_eq!(schema.check("{ listens on (default port) }").len(), 1);
    assert!(schema.check("{ listens on 8080 }").is_empty());
}

#[test]
fn a_schema_has_one_root() {
    let none = Schema::single("none.anyx", "RECORD Server WITH {port (port : Natural)},");
    assert_eq!(
        none.err().unwrap(),
        "none.anyx: no `ROOT` says what a config file holds, as `ROOT Score`"
    );
    let two = Schema::single(
        "two.anyx",
        "ROOT Server, ROOT Server, RECORD Server WITH {port (port : Natural)},",
    );
    assert_eq!(
        two.err().unwrap(),
        "two.anyx:1:14: a document has one `ROOT`"
    );
}

/// The schema's hidden field: every part the score names is one of its
/// parts, by display name or abbreviation, and no volume is over 100. Each
/// problem is reported as the schema writes it.
#[test]
fn a_score_names_only_its_own_parts() {
    let parts = r#"parts ["Soprano" as "S" (notes), "Alto" (follow "S")]"#;
    let fine = [
        format!(r#"{{ {parts}, sequence [play "Verse" without ["Alto"]] }}"#),
        format!(r#"{{ {parts}, sequence [play "Verse" with lines ["S" line 2]] }}"#),
        format!(r#"{{ {parts}, presets [preset "Sopranos" with [soloed parts ["S"]]] }}"#),
    ];
    for source in fine {
        assert_eq!(messages(&source), Vec::<String>::new(), "{source}");
    }
    // Each problem points at the literal it names.
    let at = |column: usize, message: &str| format!("score.anyx:1:{column}: {message}");
    let wrong = [
        (
            format!(r#"{{ {parts}, sequence [play "Verse" without ["X", "Y"]] }}"#),
            vec![
                at(90, r#""X" is not a part"#),
                at(95, r#""Y" is not a part"#),
            ],
        ),
        (
            format!(r#"{{ {parts}, sequence [play "Verse" with lines ["X" line 2]] }}"#),
            vec![at(93, r#""X" is not a part"#)],
        ),
        (
            format!(r#"{{ {parts}, presets [preset "Basses" with [visible parts ["B"]]] }}"#),
            vec![at(104, r#""B" is not a part"#)],
        ),
        (
            r#"{ parts ["Alto" (follow "S")] }"#.to_owned(),
            vec![at(25, r#""S" is not a part"#)],
        ),
        (
            r#"{ parts ["Words" (lyrics ["S"])] }"#.to_owned(),
            vec![at(27, r#""S" is not a part"#)],
        ),
        (
            r#"{ parts ["Loud" (notes) with [volume 101 percent]] }"#.to_owned(),
            vec![at(38, "volume 101 percent is over 100 percent")],
        ),
    ];
    for (source, expected) in wrong {
        assert_eq!(messages(&source), expected, "{source}");
    }
}

/// A problem names a literal written in two places, so it points at the
/// whole value, not at either one.
#[test]
fn a_problem_written_twice_points_at_the_whole_value() {
    let source = r#"{ parts ["Alto" (follow "S"), "Tenor" (follow "S")] }"#;
    assert_eq!(
        messages(source),
        [
            r#"score.anyx:1:1: "S" is not a part"#,
            r#"score.anyx:1:1: "S" is not a part"#
        ]
    );
}

/// A long list checks on a test thread's small stack: the evaluator shares
/// values instead of copying them, frees them without recursion, and grows
/// its stack on the heap when it runs low.
#[test]
fn a_long_list_checks_on_a_small_stack() {
    let parts: Vec<String> = (0..3000)
        .map(|number| format!(r#""Part {number}" as "P{number}" (follow "P0")"#))
        .collect();
    let source = format!("{{ parts [{}] }}", parts.join(", "));
    assert_eq!(messages(&source), Vec::<String>::new());
    let wrong = format!(
        "{}, \"Last\" (follow \"Nobody\")] }}",
        &source[..source.len() - 3]
    );
    let column = wrong.find(r#""Nobody""#).unwrap() + 1;
    assert_eq!(
        messages(&wrong),
        [format!(r#"score.anyx:1:{column}: "Nobody" is not a part"#)]
    );
}

/// A value of the wrong type is reported where it is written, deep in the
/// file, with the type it is and the type expected there.
#[test]
fn a_wrong_value_is_reported_where_it_is() {
    let source = "{
  metadata [title \"Hymn\", row height \"15\"],
  parts [\"Tenor\" as \"T\" (notes) with [octave \"low\"]],
}";
    assert_eq!(
        messages(source),
        [r#"score.anyx:2:38: `"15"` is `Text`, where `Points` is expected"#]
    );
    let source = "{
  parts [\"Tenor\" as \"T\" (notes) with [octave \"low\"]],
}";
    assert_eq!(
        messages(source),
        [r#"score.anyx:2:46: `"low"` is `Text`, where `Integer` is expected"#]
    );
}

/// A sound is named, never a General MIDI number, and a percussion part's
/// drum has its own option.
#[test]
fn a_sound_is_named() {
    let fine = r#"{ parts [
        "Violin" (notes) with [sound (violin)],
        "Alto" (notes) with [sound (chimera alto), volume 80 percent],
        "Snare" (percussion) with [drum (acoustic snare)],
    ] }"#;
    assert_eq!(messages(fine), Vec::<String>::new());
    assert_eq!(
        messages(r#"{ parts ["Violin" (notes) with [sound 41]] }"#),
        ["score.anyx:1:39: `41` is `Natural`, where `Sound` is expected"]
    );
    assert_eq!(
        messages(r#"{ parts ["Alto" (notes) with [sound (chimera alot)]] }"#),
        ["score.anyx:1:38: unknown name `chimera alot`; did you mean `chimera alto`?"]
    );
}

/// A sequence entry leaves out what it doesn't need: `with lines` and
/// `without` default to `[]`. `with only` is a constructor of its own,
/// since leaving it out means every part, not none, and it can't be given
/// with `without`.
#[test]
fn a_sequence_entry_leaves_out_what_it_does_not_need() {
    let parts = r#"parts ["Soprano" as "S" (notes), "Alto" as "A" (notes)]"#;
    let json = |entry: &str| {
        poentaro()
            .json(&format!("{{ {parts}, sequence [{entry}] }}"))
            .unwrap()["sequence"][0]
            .clone()
    };
    assert_eq!(
        json(r#"play "Verse""#),
        json(r#"play "Verse" with lines [] without []"#)
    );
    assert_eq!(
        json(r#"play "Verse" with only ["S"]"#),
        json(r#"play "Verse" with lines [] with only ["S"]"#)
    );
    assert_ne!(
        json(r#"play "Verse""#),
        json(r#"play "Verse" with only []"#)
    );
    assert!(
        !messages(&format!(
            r#"{{ {parts}, sequence [play "Verse" without ["A"] with only ["S"]] }}"#
        ))
        .is_empty()
    );
}

/// A setting is set at most once, in the metadata, in a preset's and in
/// each style, and no size or count is zero.
#[test]
fn a_setting_is_set_once_and_no_size_is_zero() {
    let fine = r#"{ metadata [
        row height (24 points),
        title style [font size (32 points), (bold) font weight, (serif) font family],
        lyrics style [(upright) font style, (show) underline, vertical padding (0 points)],
    ] }"#;
    assert_eq!(messages(fine), Vec::<String>::new());
    let at = |message: &str| format!("score.anyx:1:1: {message}");
    let wrong = [
        (
            r#"{ metadata [title "A", title "B"] }"#,
            vec![at(r#""title" is set more than once in "metadata""#)],
        ),
        (
            r#"{ metadata [title style [(bold) font weight, (regular) font weight, (italic) font style]] }"#,
            vec![at(
                r#""font weight" is set more than once in "title style""#,
            )],
        ),
        (
            r#"{ metadata [(hide) resting parts, (show) resting parts] }"#,
            vec![at(r#""resting parts" is set more than once in "metadata""#)],
        ),
        (
            r#"{ presets [preset "Big" with [] overriding [row height (30 points), row height (32 points)]] }"#,
            vec![at(r#""row height" is set more than once in "metadata""#)],
        ),
        (
            r#"{ metadata [row height (0 points), lyrics style [font size (0 points)]] }"#,
            vec![
                at(r#""row height" must not be zero"#),
                at(r#""font size" must not be zero"#),
            ],
        ),
        (
            r#"{ metadata [max measures per system 0] }"#,
            vec![at(r#""max measures per system" must not be zero"#)],
        ),
    ];
    for (source, expected) in wrong {
        assert_eq!(messages(source), expected, "{source}");
    }
}
