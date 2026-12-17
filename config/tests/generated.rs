//! The Rust module `anyx-core-generate SCHEMA --rust-config` generates for
//! Poentaro's schema reads a score as typed values, checked by the schema,
//! constraints and all.

// Its names and sizes are the schema's.
#[allow(dead_code, clippy::enum_variant_names, clippy::large_enum_variant)]
mod poentaro {
    include!("generated/poentaro.rs");
}

use anyx::Span;
use anyx_config::{Place, Written};
use poentaro::{Part, PartKind, Percentage, Score, Sound};

const SCHEMA_PATH: &str = "config/examples/poentaro.schema.anyx";
const SCHEMA: &str = include_str!("../examples/poentaro.schema.anyx");
const DEMO: &str = include_str!("../examples/demo.poentaro.anyx");

/// Regenerate it with `cargo run -p anyx-core-generate --
/// config/examples/poentaro.schema.anyx --rust-config >
/// config/tests/generated/poentaro.rs`, from the repository's root.
#[test]
fn the_generated_module_is_up_to_date() {
    let files = vec![(SCHEMA_PATH.to_owned(), SCHEMA.to_owned())];
    let schema = anyx_core_generate::load(SCHEMA, SCHEMA_PATH).unwrap();
    let generated = anyx_core_generate::rust_config(&schema, SCHEMA_PATH, &files).unwrap();
    assert!(
        generated == include_str!("generated/poentaro.rs"),
        "the generated module is out of date"
    );
}

#[test]
fn a_score_reads_as_typed_values() {
    let score: Score = poentaro::read(DEMO).unwrap();
    assert_eq!(score.parts.len(), 3);
    let Part::AsWith {
        display,
        abbreviation,
        kind,
        options,
    } = &*score.parts[0]
    else {
        panic!("{:?}", score.parts[0]);
    };
    assert_eq!((display.as_str(), abbreviation.as_str()), ("Soprano", "S"));
    assert_eq!(**kind, PartKind::Notes);
    assert_eq!(*options.instrument, "choir aahs");
    assert_eq!(*options.sound, Sound::Unset);
    assert_eq!(*options.octave, 0);
    assert_eq!(
        *options.volume,
        Percentage::Percent {
            level: Written {
                value: 80,
                place: at(DEMO, "80")
            }
        }
    );
    // Left out, so its default: an empty list.
    let smallest = poentaro::read("{}").unwrap();
    assert!(smallest.parts.is_empty() && smallest.score.is_empty());
}

/// The first place `source` writes `text`.
fn at(source: &str, text: &str) -> Option<Place> {
    let start = source.find(text).unwrap();
    let whole = Span::new(start, start + text.len());
    Some(Place {
        whole,
        content: whole,
    })
}

#[test]
fn a_value_says_where_it_is_written() {
    let source = r#"parts [
    "Tenor" as "T" (notes),
    "Alto" (follow ⁽"T") with { octave -1 },
],
metadata { (hide) resting parts },
score """
  [T] 1 2
  [T] 3 4
  """"#;
    let score = poentaro::read(source).unwrap();
    let text = |span: Span| &source[span.start..span.end];
    let whole = |place: Option<Place>| text(place.unwrap().whole);
    let content = |place: Option<Place>| text(place.unwrap().content);

    assert_eq!(whole(score.parts[0].place), r#""Tenor" as "T" (notes)"#);
    let Part::With {
        display,
        kind,
        options,
    } = &*score.parts[1]
    else {
        panic!("{:?}", score.parts[1]);
    };
    assert_eq!(content(display.place), "Alto");
    let PartKind::Follow { target } = &**kind else {
        panic!("{kind:?}");
    };
    assert_eq!((whole(target.place), content(target.place)), ("\"T\"", "T"));
    assert_eq!(whole(options.octave.place), "-1");
    assert_eq!(options.volume.place, None);
    assert_eq!(whole(score.metadata.resting.place), "hide");
    assert_eq!(score.presets.place, None);
    // A raw string's value drops its indentation; its place keeps it.
    assert_eq!(*score.score, "[T] 1 2\n[T] 3 4");
    assert!(content(score.score.place).contains("  [T] 3 4"));
}

#[test]
fn a_score_that_breaks_a_constraint_reads_as_its_problems() {
    let problems = poentaro::read(r#"{ parts ["Alto" (follow "S")] }"#).unwrap_err();
    let messages: Vec<String> = problems
        .iter()
        .map(|problem| problem.message.clone())
        .collect();
    assert_eq!(messages, [r#""S" is not a part"#]);
}
