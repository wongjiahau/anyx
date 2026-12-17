//! The Rust module `anyx-core-generate SCHEMA --rust-config` generates for
//! Poentaro's schema reads a score as typed values, checked by the schema,
//! constraints and all.

// Its names and sizes are the schema's.
#[allow(dead_code, clippy::enum_variant_names, clippy::large_enum_variant)]
mod poentaro {
    include!("generated/poentaro.rs");
}

use poentaro::{Drum, Part, PartKind, PartOptions, Percentage, Score, Sound};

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
    assert_eq!(
        score.parts[0],
        Part::AsWith {
            display: "Soprano".to_owned(),
            abbreviation: "S".to_owned(),
            kind: PartKind::Notes,
            options: PartOptions {
                instrument: "choir aahs".to_owned(),
                lowest: String::new(),
                highest: String::new(),
                sound: Sound::Unset,
                drum: Drum::Unset,
                volume: Percentage::Percent { level: 80 },
                octave: 0,
            },
        }
    );
    // Left out, so its default: an empty list.
    let smallest = poentaro::read("{}").unwrap();
    assert!(smallest.parts.is_empty() && smallest.score.is_empty());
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
