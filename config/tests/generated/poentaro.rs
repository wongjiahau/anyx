use serde::{Deserialize, Serialize};

/// The type with no values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Never {}

/// Instants and durations travel as whole milliseconds.
pub mod wire {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn millis(instant: &SystemTime) -> i64 {
        match instant.duration_since(UNIX_EPOCH) {
            Ok(after) => after.as_millis() as i64,
            Err(before) => -(before.duration().as_millis() as i64),
        }
    }

    pub fn from_millis(millis: i64) -> SystemTime {
        if millis >= 0 {
            UNIX_EPOCH + Duration::from_millis(millis as u64)
        } else {
            UNIX_EPOCH - Duration::from_millis(millis.unsigned_abs())
        }
    }

    pub mod instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &SystemTime, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_i64(millis(instant))
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<SystemTime, D::Error> {
            Ok(from_millis(i64::deserialize(deserializer)?))
        }
    }

    pub mod optional_instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Option<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
            match instant {
                Some(instant) => serializer.serialize_some(&millis(instant)),
                None => serializer.serialize_none(),
            }
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<SystemTime>, D::Error> {
            Ok(Option::<i64>::deserialize(deserializer)?.map(from_millis))
        }
    }

    pub mod duration {
        use super::*;
        pub fn serialize<S: Serializer>(duration: &Duration, serializer: S) -> Result<S::Ok, S::Error> {
            serializer.serialize_u64(duration.as_millis() as u64)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
            Ok(Duration::from_millis(u64::deserialize(deserializer)?))
        }
    }
}

/// `Score`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    #[serde(rename = "metadata")]
    pub metadata: Vec<MetadataSetting>,
    #[serde(rename = "parts")]
    pub parts: Vec<Part>,
    #[serde(rename = "sequence")]
    pub sequence: Vec<SequenceEntry>,
    #[serde(rename = "presets")]
    pub presets: Vec<Preset>,
    #[serde(rename = "score")]
    pub score: String,
    #[serde(rename = "unconverted")]
    pub unconverted: Vec<String>,
}

/// `Metadata setting`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum MetadataSetting {
    #[serde(rename = "title")]
    Title {
        #[serde(rename = "text")]
        text: String,
    },
    #[serde(rename = "subtitle")]
    Subtitle {
        #[serde(rename = "text")]
        text: String,
    },
    #[serde(rename = "author")]
    Author {
        #[serde(rename = "text")]
        text: String,
    },
    #[serde(rename = "title style")]
    TitleStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "subtitle style")]
    SubtitleStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "author style")]
    AuthorStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "sequence style")]
    SequenceStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "part legend style")]
    PartLegendStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "measure number style")]
    MeasureNumberStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "section label style")]
    SectionLabelStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "part label style")]
    PartLabelStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "page number style")]
    PageNumberStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "running title style")]
    RunningTitleStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "lyrics style")]
    LyricsStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "notes style")]
    NotesStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "chords style")]
    ChordsStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "note dash style")]
    NoteDashStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "dynamics style")]
    DynamicsStyle {
        #[serde(rename = "style")]
        style: Vec<StyleSetting>,
    },
    #[serde(rename = "row height")]
    RowHeight {
        #[serde(rename = "pixels")]
        pixels: u64,
    },
    #[serde(rename = "max measures per system")]
    MaxMeasuresPerSystem {
        #[serde(rename = "measures")]
        measures: u64,
    },
    #[serde(rename = "note number width")]
    NoteNumberWidth {
        #[serde(rename = "pixels")]
        pixels: u64,
    },
    #[serde(rename = "parts list columns")]
    PartsListColumns {
        #[serde(rename = "columns")]
        columns: u64,
    },
    #[serde(rename = "part label width pt")]
    PartLabelWidthPt {
        #[serde(rename = "points")]
        points: u64,
    },
    #[serde(rename = "page margin pt")]
    PageMarginPt {
        #[serde(rename = "points")]
        points: u64,
    },
    #[serde(rename = "dynamics font size")]
    DynamicsFontSize {
        #[serde(rename = "size")]
        size: u64,
    },
    #[serde(rename = "merge duplicate measures across parts yes")]
    MergeDuplicateMeasuresAcrossPartsYes,
    #[serde(rename = "merge duplicate measures across parts no")]
    MergeDuplicateMeasuresAcrossPartsNo,
    #[serde(rename = "hide resting parts yes")]
    HideRestingPartsYes,
    #[serde(rename = "hide resting parts no")]
    HideRestingPartsNo,
    #[serde(rename = "hide system dividers yes")]
    HideSystemDividersYes,
    #[serde(rename = "hide system dividers no")]
    HideSystemDividersNo,
    #[serde(rename = "directive row offset")]
    DirectiveRowOffset {
        #[serde(rename = "x")]
        x: i64,
        #[serde(rename = "y")]
        y: i64,
    },
    #[serde(rename = "could not convert")]
    CouldNotConvert {
        #[serde(rename = "text")]
        text: String,
    },
}

/// `Style setting`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum StyleSetting {
    #[serde(rename = "font size")]
    FontSize {
        #[serde(rename = "size")]
        size: u64,
    },
    #[serde(rename = "horizontal padding pt")]
    HorizontalPaddingPt {
        #[serde(rename = "points")]
        points: u64,
    },
    #[serde(rename = "vertical padding pt")]
    VerticalPaddingPt {
        #[serde(rename = "points")]
        points: u64,
    },
    #[serde(rename = "bold yes")]
    BoldYes,
    #[serde(rename = "bold no")]
    BoldNo,
    #[serde(rename = "italic yes")]
    ItalicYes,
    #[serde(rename = "italic no")]
    ItalicNo,
    #[serde(rename = "underline yes")]
    UnderlineYes,
    #[serde(rename = "underline no")]
    UnderlineNo,
    #[serde(rename = "font family serif")]
    FontFamilySerif,
    #[serde(rename = "font family sans serif")]
    FontFamilySansSerif,
    #[serde(rename = "font family monospace")]
    FontFamilyMonospace,
}

/// `Preset`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "preset with overriding")]
pub struct Preset {
    #[serde(rename = "name")]
    pub name: String,
    #[serde(rename = "settings")]
    pub settings: Vec<PresetSetting>,
    #[serde(rename = "metadata")]
    pub metadata: Vec<MetadataSetting>,
}

/// `Preset setting`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PresetSetting {
    #[serde(rename = "visible parts")]
    VisibleParts {
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
    #[serde(rename = "soloed parts")]
    SoloedParts {
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
    #[serde(rename = "notation")]
    Notation {
        #[serde(rename = "notation")]
        notation: Notation,
    },
}

/// `Notation`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Notation {
    #[serde(rename = "numbered")]
    Numbered,
    #[serde(rename = "violin")]
    Violin,
    #[serde(rename = "cello")]
    Cello,
    #[serde(rename = "abc")]
    Abc,
    #[serde(rename = "guitar")]
    Guitar,
    #[serde(rename = "harmonica")]
    Harmonica,
}

/// `Part`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Part {
    #[serde(rename = "with")]
    With {
        #[serde(rename = "display")]
        display: String,
        #[serde(rename = "kindField")]
        kind: PartKind,
        #[serde(rename = "options")]
        options: Vec<PartOption>,
    },
    #[serde(rename = "as with")]
    AsWith {
        #[serde(rename = "display")]
        display: String,
        #[serde(rename = "abbreviation")]
        abbreviation: String,
        #[serde(rename = "kindField")]
        kind: PartKind,
        #[serde(rename = "options")]
        options: Vec<PartOption>,
    },
    #[serde(rename = "could not convert")]
    CouldNotConvert {
        #[serde(rename = "text")]
        text: String,
    },
}

/// `Part kind`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PartKind {
    #[serde(rename = "notes")]
    Notes,
    #[serde(rename = "chords")]
    Chords,
    #[serde(rename = "percussion")]
    Percussion,
    #[serde(rename = "follow")]
    Follow {
        #[serde(rename = "target")]
        target: String,
    },
    #[serde(rename = "lyrics")]
    Lyrics {
        #[serde(rename = "targets")]
        targets: Vec<String>,
    },
}

/// `Part option`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PartOption {
    #[serde(rename = "instrument")]
    Instrument {
        #[serde(rename = "name")]
        name: String,
    },
    #[serde(rename = "range from to")]
    RangeFromTo {
        #[serde(rename = "lowest")]
        lowest: String,
        #[serde(rename = "highest")]
        highest: String,
    },
    #[serde(rename = "program")]
    Program {
        #[serde(rename = "number")]
        number: u64,
    },
    #[serde(rename = "voice")]
    Voice {
        #[serde(rename = "name")]
        name: String,
    },
    #[serde(rename = "volume percent")]
    VolumePercent {
        #[serde(rename = "level")]
        level: u64,
    },
    #[serde(rename = "octave")]
    Octave {
        #[serde(rename = "shift")]
        shift: i64,
    },
}

/// `Sequence entry`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SequenceEntry {
    #[serde(rename = "play")]
    Play {
        #[serde(rename = "label")]
        label: String,
    },
    #[serde(rename = "play without")]
    PlayWithout {
        #[serde(rename = "label")]
        label: String,
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
    #[serde(rename = "play with only")]
    PlayWithOnly {
        #[serde(rename = "label")]
        label: String,
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
    #[serde(rename = "play with lines")]
    PlayWithLines {
        #[serde(rename = "label")]
        label: String,
        #[serde(rename = "lines")]
        lines: Vec<LineChoice>,
    },
    #[serde(rename = "play with lines without")]
    PlayWithLinesWithout {
        #[serde(rename = "label")]
        label: String,
        #[serde(rename = "lines")]
        lines: Vec<LineChoice>,
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
    #[serde(rename = "play with lines with only")]
    PlayWithLinesWithOnly {
        #[serde(rename = "label")]
        label: String,
        #[serde(rename = "lines")]
        lines: Vec<LineChoice>,
        #[serde(rename = "parts")]
        parts: Vec<String>,
    },
}

/// `Line choice`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "line")]
pub struct LineChoice {
    #[serde(rename = "part")]
    pub part: String,
    #[serde(rename = "line")]
    pub line: u64,
}

/// The schema's files, each its path and text.
const FILES: &[(&str, &str)] = &[
    ("config/examples/poentaro.schema.anyx", r#"## A Poentaro score, ported from Poentaro's
## `crates/poentaro-grammar/poentaro.grammar.anyx` (master, 2026-12-01). A
## score file is one value of `ROOT`. Its notes stay in their own notation,
## in a raw string. It keeps the grammar's spelling where the core allows:
## settings a score may leave out, which are all of the metadata, a part's
## options and a style's, are lists of constructors, so a preset can hold
## the same settings to override.

ROOT Score,

RECORD Score WITH {
  metadata (metadata AS List of (Metadata setting)) DEFAULT metadata [],
  parts (parts AS List of (Part)) DEFAULT parts [],
  sequence (sequence AS List of (Sequence entry)) DEFAULT sequence [],
  presets (presets AS List of (Preset)) DEFAULT presets [],
  score (score AS Text) DEFAULT score "",
  ## Text the converter from the old syntax kept because it could not read it.
  could not convert (unconverted AS List of (Text)) DEFAULT could not convert [],
  ## Never written: the checker fills it in, and `obviously` fits only when
  ## the score has no problems: every part it names is one of its parts, and
  ## no volume is over 100 percent. Each problem left is reported.
  (checked AS (
    (wrong part names in (
      (part names in all of (parts))₎ joined with (part names in all of (sequence))₎ joined with (part names in all of (presets))
    ) among (parts))₎
    joined with (volumes over 100 percent in (parts))
  ) are none) DEFAULT obviously,
},

## ── metadata ─────────────────────────────────────────────────────────────

DATA Metadata setting WITH [
  title (text AS Text),
  subtitle (text AS Text),
  author (text AS Text),
  title style (style AS List of (Style setting)),
  subtitle style (style AS List of (Style setting)),
  author style (style AS List of (Style setting)),
  sequence style (style AS List of (Style setting)),
  part legend style (style AS List of (Style setting)),
  measure number style (style AS List of (Style setting)),
  section label style (style AS List of (Style setting)),
  part label style (style AS List of (Style setting)),
  page number style (style AS List of (Style setting)),
  running title style (style AS List of (Style setting)),
  lyrics style (style AS List of (Style setting)),
  notes style (style AS List of (Style setting)),
  chords style (style AS List of (Style setting)),
  note dash style (style AS List of (Style setting)),
  dynamics style (style AS List of (Style setting)),
  row height (pixels AS Natural),
  max measures per system (measures AS Natural),
  note number width (pixels AS Natural),
  parts list columns (columns AS Natural),
  part label width pt (points AS Natural),
  page margin pt (points AS Natural),
  dynamics font size (size AS Natural),
  merge duplicate measures across parts yes,
  merge duplicate measures across parts no,
  hide resting parts yes,
  hide resting parts no,
  hide system dividers yes,
  hide system dividers no,
  ## How far the directives above a row move, in points.
  directive row offset (x AS Integer) (y AS Integer),
  could not convert (text AS Text),
],

DATA Style setting WITH [
  font size (size AS Natural),
  horizontal padding pt (points AS Natural),
  vertical padding pt (points AS Natural),
  bold yes, bold no,
  italic yes, italic no,
  underline yes, underline no,
  font family serif, font family sans serif, font family monospace,
],

## ── presets ──────────────────────────────────────────────────────────────

## A preset's own settings, and the metadata it overrides.
DATA Preset WITH [
  preset (name AS Text) with (settings AS List of (Preset setting))
    [overriding (metadata AS List of (Metadata setting)) DEFAULT overriding []],
],

DATA Preset setting WITH [
  visible parts (parts AS List of (Text)),
  soloed parts (parts AS List of (Text)),
  notation (notation AS Notation),
],

DATA Notation WITH [numbered, violin, cello, abc, guitar, harmonica],

## ── parts ────────────────────────────────────────────────────────────────

## A part's display name, its abbreviation when it has one, its kind, and
## the options that differ from Poentaro's.
DATA Part WITH [
  (display AS Text) (kind AS Part kind) [with (options AS List of (Part option)) DEFAULT with []],
  (display AS Text) as (abbreviation AS Text) (kind AS Part kind)
    [with (options AS List of (Part option)) DEFAULT with []],
  could not convert (text AS Text),
],

DATA Part kind WITH [
  notes,
  chords,
  percussion,
  follow (target AS Text),
  lyrics (targets AS List of (Text)),
],

DATA Part option WITH [
  instrument (name AS Text),
  range from (lowest AS Text) to (highest AS Text),
  ## A General MIDI program.
  program (number AS Natural),
  ## A singing voice, such as "chimera soprano".
  voice (name AS Text),
  volume (level AS Natural) percent,
  octave (shift AS Integer),
],

## ── sequence ─────────────────────────────────────────────────────────────

## A section label, played with every part, without some, or with only some,
## and with some parts playing another of their lines.
DATA Sequence entry WITH [
  play (label AS Text),
  play (label AS Text) without (parts AS List of (Text)),
  play (label AS Text) with only (parts AS List of (Text)),
  play (label AS Text) with lines (lines AS List of (Line choice)),
  play (label AS Text) with lines (lines AS List of (Line choice)) without (parts AS List of (Text)),
  play (label AS Text) with lines (lines AS List of (Line choice)) with only (parts AS List of (Text)),
],

## `"w" line 2`: a part and the number of the line it plays.
DATA Line choice WITH [(part AS Text) line (line AS Natural)],

## ── constraints ──────────────────────────────────────────────────────────

## What a score can get wrong, each written as its message.
DATA Problem WITH [
  (name AS Text) is not a part,
  volume (level AS Natural) percent is over (limit AS Natural) percent,
],

## No problems: `obviously` fits only an empty list of them.
DATA (problems AS List of (Problem)) are none WITH [obviously AS ([]) are none],

## The names that are no part's, each a problem.
FUNCTION wrong part names in (names AS List of (Text)) among (parts AS List of (Part)) AS List of (Problem)
  IS ⁽(names) keeping only (LAMBDA name IS not ((parts) has one where (LAMBDA part IS (names of (part)) includes (name))))₎
    each as (Problem) by (LAMBDA name IS (name) is not a part),

## A part's names: its display name, and its abbreviation if it has one.
FUNCTION names of (part AS Part) AS List of (Text) IS ⁽MATCH part WITH [
  WHEN (display) (kind) with (options) THEN [display],
  WHEN (display) as (abbreviation) (kind) with (options) THEN [display, abbreviation],
  WHEN could not convert (text) THEN [],
],

## The parts a part names: the one it follows, or those whose lyrics it sings.
FUNCTION part names in (part AS Part) AS List of (Text) IS ⁽MATCH part WITH [
  WHEN (display) (kind) with (options) THEN parts named by (kind),
  WHEN (display) as (abbreviation) (kind) with (options) THEN parts named by (kind),
  WHEN could not convert (text) THEN [],
],

FUNCTION parts named by (kind AS Part kind) AS List of (Text) IS ⁽MATCH kind WITH [
  WHEN follow (target) THEN [target],
  WHEN lyrics (targets) THEN targets,
  WHEN other THEN [],
],

FUNCTION part names in (entry AS Sequence entry) AS List of (Text) IS ⁽MATCH entry WITH [
  WHEN play (label) THEN [],
  WHEN play (label) without (named) THEN named,
  WHEN play (label) with only (named) THEN named,
  WHEN play (label) with lines (lines) THEN parts chosen in (lines),
  WHEN play (label) with lines (lines) without (named) THEN (parts chosen in (lines)) joined with (named),
  WHEN play (label) with lines (lines) with only (named) THEN (parts chosen in (lines)) joined with (named),
],

FUNCTION part names in (preset AS Preset) AS List of (Text) IS ⁽MATCH preset WITH [
  WHEN preset (name) with (settings) overriding (metadata) THEN
    ⁽(settings) each as (List of (Text)) by (LAMBDA setting IS ⁽MATCH setting WITH [
      WHEN visible parts (named) THEN named,
      WHEN soloed parts (named) THEN named,
      WHEN notation (notation) THEN [],
    ])₎ joined together,
],

FUNCTION parts chosen in (lines AS List of (Line choice)) AS List of (Text)
  IS ⁽(lines) each as (Text) by (LAMBDA line IS ⁽MATCH line WITH [WHEN (part) line (number) THEN part]),

FUNCTION part names in all of (parts AS List of (Part)) AS List of (Text)
  IS ⁽(parts) each as (List of (Text)) by (LAMBDA part IS part names in (part))₎ joined together,

FUNCTION part names in all of (entries AS List of (Sequence entry)) AS List of (Text)
  IS ⁽(entries) each as (List of (Text)) by (LAMBDA entry IS part names in (entry))₎ joined together,

FUNCTION part names in all of (presets AS List of (Preset)) AS List of (Text)
  IS ⁽(presets) each as (List of (Text)) by (LAMBDA preset IS part names in (preset))₎ joined together,

## Each volume over `limit`, a problem.
FUNCTION volumes over (limit AS Natural) percent in (parts AS List of (Part)) AS List of (Problem)
  IS ⁽(parts) each as (List of (Problem)) by (LAMBDA part IS ⁽MATCH part WITH [
    WHEN (display) (kind) with (options) THEN volumes over (limit) percent among (options),
    WHEN (display) as (abbreviation) (kind) with (options) THEN volumes over (limit) percent among (options),
    WHEN could not convert (text) THEN [],
  ])₎ joined together,

FUNCTION volumes over (limit AS Natural) percent among (options AS List of (Part option)) AS List of (Problem)
  IS ⁽(options) each as (List of (Problem)) by (LAMBDA option IS ⁽MATCH option WITH [
    WHEN volume (level) percent THEN
      ⁽IF (level) is at most (limit) THEN [] ELSE [volume (level) percent is over (limit) percent],
    WHEN other THEN [],
  ])₎ joined together,
"#),
];

thread_local! {
    static SCHEMA: anyx_config::Schema = anyx_config::Schema::load("config/examples/poentaro.schema.anyx", |path: &str| {
        FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, text)| text.to_string())
            .ok_or("not one of the schema's files")
    })
    .expect("the schema checked when this was generated");
}

/// `source`, a config file, as a `Score`: checked against the schema, its
/// constraints included, with every default filled in. Each problem
/// renders as `path:line:column: message`.
pub fn read(source: &str) -> Result<Score, Vec<anyx_config::Problem>> {
    SCHEMA.with(|schema| schema.read(source))
}
