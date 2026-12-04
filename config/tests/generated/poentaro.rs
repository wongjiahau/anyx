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
    pub metadata: Metadata,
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

/// `Metadata`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    #[serde(rename = "title")]
    pub title: Title,
    #[serde(rename = "subtitle")]
    pub subtitle: Subtitle,
    #[serde(rename = "author")]
    pub author: Author,
    #[serde(rename = "titleStyle")]
    pub title_style: Style,
    #[serde(rename = "subtitleStyle")]
    pub subtitle_style: Style,
    #[serde(rename = "authorStyle")]
    pub author_style: Style,
    #[serde(rename = "sequenceStyle")]
    pub sequence_style: Style,
    #[serde(rename = "partLegendStyle")]
    pub part_legend_style: Style,
    #[serde(rename = "measureNumberStyle")]
    pub measure_number_style: Style,
    #[serde(rename = "sectionLabelStyle")]
    pub section_label_style: Style,
    #[serde(rename = "partLabelStyle")]
    pub part_label_style: Style,
    #[serde(rename = "pageNumberStyle")]
    pub page_number_style: Style,
    #[serde(rename = "runningTitleStyle")]
    pub running_title_style: Style,
    #[serde(rename = "lyricsStyle")]
    pub lyrics_style: Style,
    #[serde(rename = "notesStyle")]
    pub notes_style: Style,
    #[serde(rename = "chordsStyle")]
    pub chords_style: Style,
    #[serde(rename = "noteDashStyle")]
    pub note_dash_style: Style,
    #[serde(rename = "dynamicsStyle")]
    pub dynamics_style: Style,
    #[serde(rename = "height")]
    pub height: Length,
    #[serde(rename = "measures")]
    pub measures: Measures,
    #[serde(rename = "numberWidth")]
    pub number_width: Length,
    #[serde(rename = "columns")]
    pub columns: Columns,
    #[serde(rename = "labelWidth")]
    pub label_width: Length,
    #[serde(rename = "margin")]
    pub margin: Length,
    #[serde(rename = "size")]
    pub size: Length,
    #[serde(rename = "merging")]
    pub merging: MeasureMerging,
    #[serde(rename = "restingParts")]
    pub resting_parts: RestingParts,
    #[serde(rename = "dividers")]
    pub dividers: SystemDividers,
    #[serde(rename = "offset")]
    pub offset: DirectiveRowOffset,
    #[serde(rename = "texts")]
    pub texts: Vec<String>,
}

/// `Title`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Title {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "title")]
    Title {
        #[serde(rename = "text")]
        text: String,
    },
}

/// `Subtitle`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Subtitle {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "subtitle")]
    Subtitle {
        #[serde(rename = "text")]
        text: String,
    },
}

/// `Author`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Author {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "author")]
    Author {
        #[serde(rename = "text")]
        text: String,
    },
}

/// `Length`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Length {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "points")]
    Points {
        #[serde(rename = "count")]
        count: u64,
    },
}

/// `Measures`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Measures {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "measures")]
    Measures {
        #[serde(rename = "count")]
        count: u64,
    },
}

/// `Columns`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Columns {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "columns")]
    Columns {
        #[serde(rename = "count")]
        count: u64,
    },
}

/// `Measure merging`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum MeasureMerging {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "duplicate measures across parts")]
    DuplicateMeasuresAcrossParts {
        #[serde(rename = "merging")]
        merging: Merging,
    },
}

/// `Merging`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Merging {
    #[serde(rename = "merge")]
    Merge,
    #[serde(rename = "separate")]
    Separate,
}

/// `Resting parts`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum RestingParts {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "resting parts")]
    RestingParts {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
}

/// `System dividers`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SystemDividers {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "system dividers")]
    SystemDividers {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
}

/// `Visibility`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Visibility {
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "hide")]
    Hide,
}

/// `Directive row offset`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum DirectiveRowOffset {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "directive row offset")]
    DirectiveRowOffset {
        #[serde(rename = "x")]
        x: i64,
        #[serde(rename = "y")]
        y: i64,
    },
}

/// `Style`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(rename = "size")]
    pub size: Length,
    #[serde(rename = "horizontal")]
    pub horizontal: Length,
    #[serde(rename = "vertical")]
    pub vertical: Length,
    #[serde(rename = "weight")]
    pub weight: FontWeight,
    #[serde(rename = "slant")]
    pub slant: FontStyle,
    #[serde(rename = "underline")]
    pub underline: Underline,
    #[serde(rename = "family")]
    pub family: FontFamily,
}

/// `Font weight`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontWeight {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "regular")]
    Regular,
    #[serde(rename = "bold")]
    Bold,
}

/// `Font style`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontStyle {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "upright")]
    Upright,
    #[serde(rename = "italic")]
    Italic,
}

/// `Underline`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Underline {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "underline")]
    Underline {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
}

/// `Font family`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontFamily {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "serif")]
    Serif,
    #[serde(rename = "sans serif")]
    SansSerif,
    #[serde(rename = "monospace")]
    Monospace,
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
    pub metadata: Metadata,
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
    #[serde(rename = "sound")]
    Sound {
        #[serde(rename = "sound")]
        sound: Sound,
    },
    #[serde(rename = "drum")]
    Drum {
        #[serde(rename = "drum")]
        drum: Drum,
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

/// `Sound`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Sound {
    #[serde(rename = "chimera soprano")]
    ChimeraSoprano,
    #[serde(rename = "chimera alto")]
    ChimeraAlto,
    #[serde(rename = "chimera tenor")]
    ChimeraTenor,
    #[serde(rename = "chimera bass")]
    ChimeraBass,
    #[serde(rename = "acoustic grand piano")]
    AcousticGrandPiano,
    #[serde(rename = "bright acoustic piano")]
    BrightAcousticPiano,
    #[serde(rename = "electric grand piano")]
    ElectricGrandPiano,
    #[serde(rename = "honky tonk piano")]
    HonkyTonkPiano,
    #[serde(rename = "electric piano one")]
    ElectricPianoOne,
    #[serde(rename = "electric piano two")]
    ElectricPianoTwo,
    #[serde(rename = "harpsichord")]
    Harpsichord,
    #[serde(rename = "clavinet")]
    Clavinet,
    #[serde(rename = "celesta")]
    Celesta,
    #[serde(rename = "glockenspiel")]
    Glockenspiel,
    #[serde(rename = "music box")]
    MusicBox,
    #[serde(rename = "vibraphone")]
    Vibraphone,
    #[serde(rename = "marimba")]
    Marimba,
    #[serde(rename = "xylophone")]
    Xylophone,
    #[serde(rename = "tubular bells")]
    TubularBells,
    #[serde(rename = "dulcimer")]
    Dulcimer,
    #[serde(rename = "drawbar organ")]
    DrawbarOrgan,
    #[serde(rename = "percussive organ")]
    PercussiveOrgan,
    #[serde(rename = "rock organ")]
    RockOrgan,
    #[serde(rename = "church organ")]
    ChurchOrgan,
    #[serde(rename = "reed organ")]
    ReedOrgan,
    #[serde(rename = "accordion")]
    Accordion,
    #[serde(rename = "harmonica")]
    Harmonica,
    #[serde(rename = "tango accordion")]
    TangoAccordion,
    #[serde(rename = "acoustic guitar nylon")]
    AcousticGuitarNylon,
    #[serde(rename = "acoustic guitar steel")]
    AcousticGuitarSteel,
    #[serde(rename = "electric guitar jazz")]
    ElectricGuitarJazz,
    #[serde(rename = "electric guitar clean")]
    ElectricGuitarClean,
    #[serde(rename = "electric guitar muted")]
    ElectricGuitarMuted,
    #[serde(rename = "overdriven guitar")]
    OverdrivenGuitar,
    #[serde(rename = "distortion guitar")]
    DistortionGuitar,
    #[serde(rename = "guitar harmonics")]
    GuitarHarmonics,
    #[serde(rename = "acoustic bass")]
    AcousticBass,
    #[serde(rename = "electric bass finger")]
    ElectricBassFinger,
    #[serde(rename = "electric bass pick")]
    ElectricBassPick,
    #[serde(rename = "fretless bass")]
    FretlessBass,
    #[serde(rename = "slap bass one")]
    SlapBassOne,
    #[serde(rename = "slap bass two")]
    SlapBassTwo,
    #[serde(rename = "synth bass one")]
    SynthBassOne,
    #[serde(rename = "synth bass two")]
    SynthBassTwo,
    #[serde(rename = "violin")]
    Violin,
    #[serde(rename = "viola")]
    Viola,
    #[serde(rename = "cello")]
    Cello,
    #[serde(rename = "contrabass")]
    Contrabass,
    #[serde(rename = "tremolo strings")]
    TremoloStrings,
    #[serde(rename = "pizzicato strings")]
    PizzicatoStrings,
    #[serde(rename = "orchestral harp")]
    OrchestralHarp,
    #[serde(rename = "timpani")]
    Timpani,
    #[serde(rename = "string ensemble one")]
    StringEnsembleOne,
    #[serde(rename = "string ensemble two")]
    StringEnsembleTwo,
    #[serde(rename = "synth strings one")]
    SynthStringsOne,
    #[serde(rename = "synth strings two")]
    SynthStringsTwo,
    #[serde(rename = "choir aahs")]
    ChoirAahs,
    #[serde(rename = "voice oohs")]
    VoiceOohs,
    #[serde(rename = "synth voice")]
    SynthVoice,
    #[serde(rename = "orchestra hit")]
    OrchestraHit,
    #[serde(rename = "trumpet")]
    Trumpet,
    #[serde(rename = "trombone")]
    Trombone,
    #[serde(rename = "tuba")]
    Tuba,
    #[serde(rename = "muted trumpet")]
    MutedTrumpet,
    #[serde(rename = "french horn")]
    FrenchHorn,
    #[serde(rename = "brass section")]
    BrassSection,
    #[serde(rename = "synth brass one")]
    SynthBrassOne,
    #[serde(rename = "synth brass two")]
    SynthBrassTwo,
    #[serde(rename = "soprano sax")]
    SopranoSax,
    #[serde(rename = "alto sax")]
    AltoSax,
    #[serde(rename = "tenor sax")]
    TenorSax,
    #[serde(rename = "baritone sax")]
    BaritoneSax,
    #[serde(rename = "oboe")]
    Oboe,
    #[serde(rename = "english horn")]
    EnglishHorn,
    #[serde(rename = "bassoon")]
    Bassoon,
    #[serde(rename = "clarinet")]
    Clarinet,
    #[serde(rename = "piccolo")]
    Piccolo,
    #[serde(rename = "flute")]
    Flute,
    #[serde(rename = "recorder")]
    Recorder,
    #[serde(rename = "pan flute")]
    PanFlute,
    #[serde(rename = "blown bottle")]
    BlownBottle,
    #[serde(rename = "shakuhachi")]
    Shakuhachi,
    #[serde(rename = "whistle")]
    Whistle,
    #[serde(rename = "ocarina")]
    Ocarina,
    #[serde(rename = "square lead")]
    SquareLead,
    #[serde(rename = "sawtooth lead")]
    SawtoothLead,
    #[serde(rename = "calliope lead")]
    CalliopeLead,
    #[serde(rename = "chiff lead")]
    ChiffLead,
    #[serde(rename = "charang lead")]
    CharangLead,
    #[serde(rename = "voice lead")]
    VoiceLead,
    #[serde(rename = "fifths lead")]
    FifthsLead,
    #[serde(rename = "bass and lead")]
    BassAndLead,
    #[serde(rename = "new age pad")]
    NewAgePad,
    #[serde(rename = "warm pad")]
    WarmPad,
    #[serde(rename = "polysynth pad")]
    PolysynthPad,
    #[serde(rename = "choir pad")]
    ChoirPad,
    #[serde(rename = "bowed pad")]
    BowedPad,
    #[serde(rename = "metallic pad")]
    MetallicPad,
    #[serde(rename = "halo pad")]
    HaloPad,
    #[serde(rename = "sweep pad")]
    SweepPad,
    #[serde(rename = "rain effect")]
    RainEffect,
    #[serde(rename = "soundtrack effect")]
    SoundtrackEffect,
    #[serde(rename = "crystal effect")]
    CrystalEffect,
    #[serde(rename = "atmosphere effect")]
    AtmosphereEffect,
    #[serde(rename = "brightness effect")]
    BrightnessEffect,
    #[serde(rename = "goblins effect")]
    GoblinsEffect,
    #[serde(rename = "echoes effect")]
    EchoesEffect,
    #[serde(rename = "science fiction effect")]
    ScienceFictionEffect,
    #[serde(rename = "sitar")]
    Sitar,
    #[serde(rename = "banjo")]
    Banjo,
    #[serde(rename = "shamisen")]
    Shamisen,
    #[serde(rename = "koto")]
    Koto,
    #[serde(rename = "kalimba")]
    Kalimba,
    #[serde(rename = "bagpipe")]
    Bagpipe,
    #[serde(rename = "fiddle")]
    Fiddle,
    #[serde(rename = "shanai")]
    Shanai,
    #[serde(rename = "tinkle bell")]
    TinkleBell,
    #[serde(rename = "agogo")]
    Agogo,
    #[serde(rename = "steel drums")]
    SteelDrums,
    #[serde(rename = "woodblock")]
    Woodblock,
    #[serde(rename = "taiko drum")]
    TaikoDrum,
    #[serde(rename = "melodic tom")]
    MelodicTom,
    #[serde(rename = "synth drum")]
    SynthDrum,
    #[serde(rename = "reverse cymbal")]
    ReverseCymbal,
    #[serde(rename = "guitar fret noise")]
    GuitarFretNoise,
    #[serde(rename = "breath noise")]
    BreathNoise,
    #[serde(rename = "seashore")]
    Seashore,
    #[serde(rename = "bird tweet")]
    BirdTweet,
    #[serde(rename = "telephone ring")]
    TelephoneRing,
    #[serde(rename = "helicopter")]
    Helicopter,
    #[serde(rename = "applause")]
    Applause,
    #[serde(rename = "gunshot")]
    Gunshot,
}

/// `Drum`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Drum {
    #[serde(rename = "acoustic bass drum")]
    AcousticBassDrum,
    #[serde(rename = "bass drum")]
    BassDrum,
    #[serde(rename = "side stick")]
    SideStick,
    #[serde(rename = "acoustic snare")]
    AcousticSnare,
    #[serde(rename = "hand clap")]
    HandClap,
    #[serde(rename = "electric snare")]
    ElectricSnare,
    #[serde(rename = "low floor tom")]
    LowFloorTom,
    #[serde(rename = "closed hi hat")]
    ClosedHiHat,
    #[serde(rename = "high floor tom")]
    HighFloorTom,
    #[serde(rename = "pedal hi hat")]
    PedalHiHat,
    #[serde(rename = "low tom")]
    LowTom,
    #[serde(rename = "open hi hat")]
    OpenHiHat,
    #[serde(rename = "low middle tom")]
    LowMiddleTom,
    #[serde(rename = "high middle tom")]
    HighMiddleTom,
    #[serde(rename = "crash cymbal one")]
    CrashCymbalOne,
    #[serde(rename = "high tom")]
    HighTom,
    #[serde(rename = "ride cymbal one")]
    RideCymbalOne,
    #[serde(rename = "chinese cymbal")]
    ChineseCymbal,
    #[serde(rename = "ride bell")]
    RideBell,
    #[serde(rename = "tambourine")]
    Tambourine,
    #[serde(rename = "splash cymbal")]
    SplashCymbal,
    #[serde(rename = "cowbell")]
    Cowbell,
    #[serde(rename = "crash cymbal two")]
    CrashCymbalTwo,
    #[serde(rename = "vibraslap")]
    Vibraslap,
    #[serde(rename = "ride cymbal two")]
    RideCymbalTwo,
    #[serde(rename = "high bongo")]
    HighBongo,
    #[serde(rename = "low bongo")]
    LowBongo,
    #[serde(rename = "muted high conga")]
    MutedHighConga,
    #[serde(rename = "open high conga")]
    OpenHighConga,
    #[serde(rename = "low conga")]
    LowConga,
    #[serde(rename = "high timbale")]
    HighTimbale,
    #[serde(rename = "low timbale")]
    LowTimbale,
    #[serde(rename = "high agogo")]
    HighAgogo,
    #[serde(rename = "low agogo")]
    LowAgogo,
    #[serde(rename = "cabasa")]
    Cabasa,
    #[serde(rename = "maracas")]
    Maracas,
    #[serde(rename = "short whistle")]
    ShortWhistle,
    #[serde(rename = "long whistle")]
    LongWhistle,
    #[serde(rename = "short guiro")]
    ShortGuiro,
    #[serde(rename = "long guiro")]
    LongGuiro,
    #[serde(rename = "claves")]
    Claves,
    #[serde(rename = "high wood block")]
    HighWoodBlock,
    #[serde(rename = "low wood block")]
    LowWoodBlock,
    #[serde(rename = "muted cuica")]
    MutedCuica,
    #[serde(rename = "open cuica")]
    OpenCuica,
    #[serde(rename = "muted triangle")]
    MutedTriangle,
    #[serde(rename = "open triangle")]
    OpenTriangle,
}

/// `Sequence entry`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SequenceEntry {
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
## in a raw string. Its metadata and each style are records: a setting is
## set at most once, and one a score leaves out is `unset`. In the metadata
## that is Poentaro's default; in a preset, it is what the metadata says.

ROOT Score,

RECORD Score WITH {
    metadata (metadata : Metadata) DEFAULT metadata {},
    parts (parts : List of ⁽Part) DEFAULT parts [],
    sequence (sequence : List of ⁽Sequence entry) DEFAULT sequence [],
    presets (presets : List of ⁽Preset) DEFAULT presets [],
    score (score : Text) DEFAULT score "",
    ## Text the converter from the old syntax kept because it could not read it.
    could not convert (unconverted : List of ⁽Text) DEFAULT could not convert [],
    ## Never written: the checker fills it in, and `obviously` fits only when
    ## the score has no problems: every part it names is one of its parts, and
    ## no volume is over 100 percent. Each problem left is reported.
    checked : (
        ([
            wrong part names in (
                (part names in all of ⁽parts) joined with (part names in all of ⁽sequence)₎
                    joined with ⁽part names in all of ⁽presets
            ) among ⁽parts,
            volumes over 100 percent in ⁽parts,
            problems in ⁽metadata,
            problems in all of the presets ⁽presets,
        ] : List of (List of (Problem))) joined together
    ) are none₎
        DEFAULT obviously,
},

## ── metadata ─────────────────────────────────────────────────────────────

## `{ (title "Hymn"), row height (24 points), title style { (bold) } }`.
RECORD Metadata WITH {
    (title : Title) DEFAULT (unset),
    (subtitle : Subtitle) DEFAULT (unset),
    (author : Author) DEFAULT (unset),
    title style (title style : Style) DEFAULT title style {},
    subtitle style (subtitle style : Style) DEFAULT subtitle style {},
    author style (author style : Style) DEFAULT author style {},
    sequence style (sequence style : Style) DEFAULT sequence style {},
    part legend style (part legend style : Style) DEFAULT part legend style {},
    measure number style (measure number style : Style) DEFAULT measure number style {},
    section label style (section label style : Style) DEFAULT section label style {},
    part label style (part label style : Style) DEFAULT part label style {},
    page number style (page number style : Style) DEFAULT page number style {},
    running title style (running title style : Style) DEFAULT running title style {},
    lyrics style (lyrics style : Style) DEFAULT lyrics style {},
    notes style (notes style : Style) DEFAULT notes style {},
    chords style (chords style : Style) DEFAULT chords style {},
    note dash style (note dash style : Style) DEFAULT note dash style {},
    dynamics style (dynamics style : Style) DEFAULT dynamics style {},
    ## The height of a row. A font size a style leaves unset is worked out
    ## from it.
    row height (height : Length) DEFAULT row height (unset),
    at most (measures : Measures) per system DEFAULT at most (unset) per system,
    note number width (number width : Length) DEFAULT note number width (unset),
    parts list in (columns : Columns) DEFAULT parts list in (unset),
    part label width (label width : Length) DEFAULT part label width (unset),
    page margin (margin : Length) DEFAULT page margin (unset),
    dynamics font size (size : Length) DEFAULT dynamics font size (unset),
    (merging : Measure merging) DEFAULT (unset),
    (resting parts : Resting parts) DEFAULT (unset),
    (dividers : System dividers) DEFAULT (unset),
    (offset : Directive row offset) DEFAULT (unset),
    ## Text the converter from the old syntax kept because it could not read it.
    could not convert (texts : List of (Text)) DEFAULT could not convert [],
},

DATA Title WITH [unset, title (text : Text)],

DATA Subtitle WITH [unset, subtitle (text : Text)],

DATA Author WITH [unset, author (text : Text)],

## A length on the page: `12 points`.
DATA Length WITH [unset, (count : Natural) points],

DATA Measures WITH [unset, (count : Natural) measures],

DATA Columns WITH [unset, (count : Natural) columns],

## `((merge) duplicate measures across parts)`: whether measures that are
## the same in several parts are drawn once.
DATA Measure merging WITH [unset, (merging : Merging) duplicate measures across parts],

DATA Merging WITH [merge, separate],

## `((hide) resting parts)`.
DATA Resting parts WITH [unset, (visibility : Visibility) resting parts],

## `((show) system dividers)`.
DATA System dividers WITH [unset, (visibility : Visibility) system dividers],

## Whether something on the page is drawn.
DATA Visibility WITH [show, hide],

## How far the directives above a row move, in points.
DATA Directive row offset WITH [unset, directive row offset (x : Integer) (y : Integer)],

## How one kind of text looks: `{ font size (32 points), (bold), (serif) }`.
## A setting left unset is Poentaro's default for that kind, as Poentaro
## works it out (`src/grouper`, 2026-12-04):
##
##
## - font size: 150 percent of the row height for the title, 80 for the
##   subtitle, 60 for the author, part legend, page number, running title
##   and lyrics, and 55 for dynamics; 12 points for the sequence, section
##   label and part label, and 10 for measure numbers; the notes and chords
##   as big as the lyrics, and the note dash as big as the notes.
## - padding: 4 points above and below the title, subtitle, author and
##   part legend; 4 points beside the lyrics, notes, chords and note dash,
##   and 12 above and below the lyrics; none elsewhere.
## - font weight: bold for the section label and dynamics, regular for the
##   rest. Font style: italic for the section label, dynamics, subtitle and
##   running title, upright for the rest. Underline: hidden.
## - font family: serif for the title, subtitle, author, part legend,
##   running title, lyrics and dynamics; monospace for the notes, chords
##   and note dash; sans serif for the rest.
RECORD Style WITH {
    font size (size : Length) DEFAULT font size (unset),
    horizontal padding (horizontal : Length) DEFAULT horizontal padding (unset),
    vertical padding (vertical : Length) DEFAULT vertical padding (unset),
    (weight : Font weight) DEFAULT (unset),
    (slant : Font style) DEFAULT (unset),
    (underline : Underline) DEFAULT (unset),
    (family : Font family) DEFAULT (unset),
},

DATA Font weight WITH [unset, regular, bold],

DATA Font style WITH [unset, upright, italic],

## `((show) underline)`.
DATA Underline WITH [unset, (visibility : Visibility) underline],

DATA Font family WITH [unset, serif, sans serif, monospace],

## ── presets ──────────────────────────────────────────────────────────────

## A preset's own settings, and the metadata it overrides.
DATA Preset WITH [
    preset (name : Text) with (settings : List of ⁽Preset setting) [
        overriding (metadata : Metadata) DEFAULT overriding {},
    ],
],

DATA Preset setting WITH [
    visible parts ⁽parts : List of ⁽Text,
    soloed parts ⁽parts : List of ⁽Text,
    notation ⁽notation : Notation,
],

DATA Notation WITH [numbered, violin, cello, abc, guitar, harmonica],

## ── parts ────────────────────────────────────────────────────────────────

## A part's display name, its abbreviation when it has one, its kind, and
## the options that differ from Poentaro's.
DATA Part WITH [
    display : Text₎ (kind : Part kind) [with (options : List of ⁽Part option) DEFAULT with []],
    display : Text₎
        as (abbreviation : Text) (kind : Part kind) [
            with (options : List of ⁽Part option) DEFAULT with [],
        ],
    could not convert ⁽text : Text,
],

DATA Part kind WITH [
    notes,
    chords,
    percussion,
    follow ⁽target : Text,
    lyrics ⁽targets : List of ⁽Text,
],

DATA Part option WITH [
    instrument ⁽name : Text,
    range from (lowest : Text) to ⁽highest : Text,
    ## `sound (choir aahs)`, `sound (chimera soprano)`.
    sound ⁽sound : Sound,
    ## A percussion part's drum: `drum (acoustic snare)`.
    drum ⁽drum : Drum,
    volume (level : Natural) percent,
    octave ⁽shift : Integer,
],

## A part's sound: a sung Chimera voice, which sings the part's lyrics, or
## a General MIDI program, by its name in General MIDI's order, from
## `acoustic grand piano` (program 0) to `gunshot` (127). A number in a
## name is spelled out, and what General MIDI puts in parentheses is part
## of the name: `acoustic guitar nylon`, `square lead`, `rain effect`.
DATA Sound WITH [
    chimera soprano,
    chimera alto,
    chimera tenor,
    chimera bass,
    acoustic grand piano,
    bright acoustic piano,
    electric grand piano,
    honky tonk piano,
    electric piano one,
    electric piano two,
    harpsichord,
    clavinet,
    celesta,
    glockenspiel,
    music box,
    vibraphone,
    marimba,
    xylophone,
    tubular bells,
    dulcimer,
    drawbar organ,
    percussive organ,
    rock organ,
    church organ,
    reed organ,
    accordion,
    harmonica,
    tango accordion,
    acoustic guitar nylon,
    acoustic guitar steel,
    electric guitar jazz,
    electric guitar clean,
    electric guitar muted,
    overdriven guitar,
    distortion guitar,
    guitar harmonics,
    acoustic bass,
    electric bass finger,
    electric bass pick,
    fretless bass,
    slap bass one,
    slap bass two,
    synth bass one,
    synth bass two,
    violin,
    viola,
    cello,
    contrabass,
    tremolo strings,
    pizzicato strings,
    orchestral harp,
    timpani,
    string ensemble one,
    string ensemble two,
    synth strings one,
    synth strings two,
    choir aahs,
    voice oohs,
    synth voice,
    orchestra hit,
    trumpet,
    trombone,
    tuba,
    muted trumpet,
    french horn,
    brass section,
    synth brass one,
    synth brass two,
    soprano sax,
    alto sax,
    tenor sax,
    baritone sax,
    oboe,
    english horn,
    bassoon,
    clarinet,
    piccolo,
    flute,
    recorder,
    pan flute,
    blown bottle,
    shakuhachi,
    whistle,
    ocarina,
    square lead,
    sawtooth lead,
    calliope lead,
    chiff lead,
    charang lead,
    voice lead,
    fifths lead,
    bass and lead,
    new age pad,
    warm pad,
    polysynth pad,
    choir pad,
    bowed pad,
    metallic pad,
    halo pad,
    sweep pad,
    rain effect,
    soundtrack effect,
    crystal effect,
    atmosphere effect,
    brightness effect,
    goblins effect,
    echoes effect,
    science fiction effect,
    sitar,
    banjo,
    shamisen,
    koto,
    kalimba,
    bagpipe,
    fiddle,
    shanai,
    tinkle bell,
    agogo,
    steel drums,
    woodblock,
    taiko drum,
    melodic tom,
    synth drum,
    reverse cymbal,
    guitar fret noise,
    breath noise,
    seashore,
    bird tweet,
    telephone ring,
    helicopter,
    applause,
    gunshot,
],

## A percussion part's drum: a General MIDI percussion key, by its name,
## from `acoustic bass drum` (key 35) to `open triangle` (81).
DATA Drum WITH [
    acoustic bass drum,
    bass drum,
    side stick,
    acoustic snare,
    hand clap,
    electric snare,
    low floor tom,
    closed hi hat,
    high floor tom,
    pedal hi hat,
    low tom,
    open hi hat,
    low middle tom,
    high middle tom,
    crash cymbal one,
    high tom,
    ride cymbal one,
    chinese cymbal,
    ride bell,
    tambourine,
    splash cymbal,
    cowbell,
    crash cymbal two,
    vibraslap,
    ride cymbal two,
    high bongo,
    low bongo,
    muted high conga,
    open high conga,
    low conga,
    high timbale,
    low timbale,
    high agogo,
    low agogo,
    cabasa,
    maracas,
    short whistle,
    long whistle,
    short guiro,
    long guiro,
    claves,
    high wood block,
    low wood block,
    muted cuica,
    open cuica,
    muted triangle,
    open triangle,
],

## ── sequence ─────────────────────────────────────────────────────────────

## A section label, played with every part, without some, or with only some,
## and with some parts playing another of their lines.
DATA Sequence entry WITH [
    play (label : Text) [with lines (lines : List of ⁽Line choice) DEFAULT with lines []] [
        without (parts : List of ⁽Text) DEFAULT without [],
    ],
    play (label : Text) [
        with lines (lines : List of ⁽Line choice) DEFAULT with lines [],
    ] with only ⁽parts : List of ⁽Text,
],

## `"w" line 2`: a part and the number of the line it plays.
DATA Line choice WITH [part : Text₎ line ⁽line : Natural],

## ── constraints ──────────────────────────────────────────────────────────

## What a score can get wrong, each written as its message.
DATA Problem WITH [
    name : Text₎ is not a part,
    volume (level : Natural) percent is over (limit : Natural) percent,
    ## `"row height" must not be zero`.
    (setting : Text) must not be zero,
],

## No problems: `obviously` fits only an empty list of them.
DATA (problems : List of ⁽Problem) are none WITH [obviously : [] are none],

## The names that are no part's, each a problem.
FUNCTION wrong part names in (names : List of ⁽Text) among (parts : List of ⁽Part) : List of (
    Problem
) = ⁽names₎
    keeping only (
        LAMBDA name = not ⁽parts₎ has one where ⁽LAMBDA part = (names of ⁽part) includes ⁽name
    )₎
    each turned into ⁽LAMBDA name = (name) is not a part,

## A part's names: its display name, and its abbreviation if it has one.
FUNCTION names of (part : Part) : List of (Text) = ⁽MATCH part WITH [
    WHEN (display) (kind) with (options) THEN [display],
    WHEN (display) as (abbreviation) (kind) with (options) THEN [display, abbreviation],
    WHEN could not convert (text) THEN [],
],

## The parts a part names: the one it follows, or those whose lyrics it sings.
FUNCTION part names in (part : Part) : List of (Text) = ⁽MATCH part WITH [
    WHEN (display) (kind) with (options) THEN parts named by ⁽kind,
    WHEN (display) as (abbreviation) (kind) with (options) THEN parts named by ⁽kind,
    WHEN could not convert (text) THEN [],
],

FUNCTION parts named by (kind : Part kind) : List of (Text) = ⁽MATCH kind WITH [
    WHEN follow (target) THEN [target],
    WHEN lyrics (targets) THEN targets,
    WHEN other THEN [],
],

FUNCTION part names in (entry : Sequence entry) : List of (Text) = ⁽MATCH entry WITH [
    WHEN play (label) with lines (lines) without (named) THEN (
        parts chosen in ⁽lines
    ) joined with ⁽named,
    WHEN play (label) with lines (lines) with only (named) THEN (
        parts chosen in ⁽lines
    ) joined with ⁽named,
],

FUNCTION part names in (preset : Preset) : List of (Text) = ⁽MATCH preset WITH [
    WHEN preset (name) with (settings) overriding (metadata) THEN ⁽settings₎
        each as (List of ⁽Text) by (
            LAMBDA setting = ⁽MATCH setting WITH [
                WHEN visible parts (named) THEN named,
                WHEN soloed parts (named) THEN named,
                WHEN notation (notation) THEN [],
            ]
        )₎
        joined together,
],

FUNCTION parts chosen in (lines : List of ⁽Line choice) : List of (Text) = (lines) each as (
    Text
) by ⁽LAMBDA line = ⁽MATCH line WITH [WHEN (part) line (number) THEN part],

FUNCTION part names in all of (parts : List of ⁽Part) : List of (Text) = ⁽parts₎
    each turned into (LAMBDA part = part names in ⁽part)₎
    joined together,

FUNCTION part names in all of (entries : List of ⁽Sequence entry) : List of (Text) = ⁽entries₎
    each turned into (LAMBDA entry = part names in ⁽entry)₎
    joined together,

FUNCTION part names in all of (presets : List of ⁽Preset) : List of (Text) = ⁽presets₎
    each turned into (LAMBDA preset = part names in ⁽preset)₎
    joined together,

## Each volume over `limit`, a problem.
FUNCTION volumes over (limit : Natural) percent in (parts : List of ⁽Part) : List of (
    Problem
) = ⁽parts₎
    each as (List of ⁽Problem) by (
        LAMBDA part = ⁽MATCH part WITH [
            WHEN (display) (kind) with (options) THEN volumes over (limit) percent among ⁽options,
            WHEN (display) as (abbreviation) (kind) with (options) THEN volumes over (
                limit
            ) percent among ⁽options,
            WHEN could not convert (text) THEN [],
        ]
    )₎
    joined together,

FUNCTION volumes over (limit : Natural) percent among (
    options : List of ⁽Part option
) : List of (Problem) = ⁽options₎
    each as (List of ⁽Problem) by (
        LAMBDA option = ⁽MATCH option WITH [
            WHEN volume (level) percent THEN ⁽IF level <= limit THEN [] ELSE [
                volume (level) percent is over (limit) percent,
            ],
            WHEN other THEN [],
        ]
    )₎
    joined together,

## ── sizes that aren't zero ──────────────────────────────────────────────

## The metadata's problems, or a preset's: a zero where a size or a count
## must be more.
FUNCTION problems in (metadata : Metadata) : List of (Problem) = ⁽LET {
    (title), (subtitle), (author),
    title style (title style),
    subtitle style (subtitle style),
    author style (author style),
    sequence style (sequence style),
    part legend style (part legend style),
    measure number style (measure number style),
    section label style (section label style),
    part label style (part label style),
    page number style (page number style),
    running title style (running title style),
    lyrics style (lyrics style),
    notes style (notes style),
    chords style (chords style),
    note dash style (note dash style),
    dynamics style (dynamics style),
    row height (height),
    at most (measures) per system,
    note number width (number width),
    parts list in (columns),
    part label width (label width),
    page margin (margin),
    dynamics font size (dynamics size),
    ETC
} BE metadata IN (
    [
        problems of "row height" at (height),
        problems of "measures per system" at (measures),
        problems of "parts list columns" at (columns),
        problems of "dynamics font size" at (dynamics size),
        problems in (title style),
        problems in (subtitle style),
        problems in (author style),
        problems in (sequence style),
        problems in (part legend style),
        problems in (measure number style),
        problems in (section label style),
        problems in (part label style),
        problems in (page number style),
        problems in (running title style),
        problems in (lyrics style),
        problems in (notes style),
        problems in (chords style),
        problems in (note dash style),
        problems in (dynamics style),
    ] : List of (List of (Problem))
) joined together,

FUNCTION problems in all of the presets (presets : List of (Preset)) : List of (Problem) =
    ((presets) each as (List of (Problem)) by (LAMBDA preset = ⁽MATCH preset WITH [
        WHEN preset (name) with (settings) overriding (metadata) THEN problems in (metadata),
    ])) joined together,

## A style's problems: a zero font size.
FUNCTION problems in (style : Style) : List of (Problem) =
    ⁽LET { font size (size), ETC } BE style IN problems of "font size" at (size),

FUNCTION problems of (setting : Text) at (length : Length) : List of (Problem) = ⁽MATCH length WITH [
    WHEN unset THEN [],
    WHEN (count) points THEN problems of (setting) counting (count),
],

FUNCTION problems of (setting : Text) at (measures : Measures) : List of (Problem) = ⁽MATCH measures WITH [
    WHEN unset THEN [],
    WHEN (count) measures THEN problems of (setting) counting (count),
],

FUNCTION problems of (setting : Text) at (columns : Columns) : List of (Problem) = ⁽MATCH columns WITH [
    WHEN unset THEN [],
    WHEN (count) columns THEN problems of (setting) counting (count),
],

## None, unless `count` is zero.
FUNCTION problems of (setting : Text) counting (count : Natural) : List of (Problem) =
    ⁽IF (count) <= 0 THEN [(setting) must not be zero] ELSE [],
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
