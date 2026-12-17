use serde::{Deserialize, Serialize};

/// The type with no values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Never {}

/// Instants and durations travel as whole milliseconds.
pub mod wire {
    use serde::{Deserialize, Deserializer, Serializer};
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    pub fn millis(instant: &SystemTime) -> i64 {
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

use anyx_config::Written;

/// The `wire` modules for a time that says where it is written.
mod written_wire {
    use super::wire::{from_millis, millis};
    use anyx_config::Written;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::time::{Duration, SystemTime};

    pub mod instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Written<SystemTime>, serializer: S) -> Result<S::Ok, S::Error> {
            instant.as_ref().map(millis).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<SystemTime>, D::Error> {
            Ok(Written::<i64>::deserialize(deserializer)?.map(from_millis))
        }
    }

    pub mod optional_instant {
        use super::*;
        pub fn serialize<S: Serializer>(instant: &Written<Option<SystemTime>>, serializer: S) -> Result<S::Ok, S::Error> {
            instant.as_ref().map(|instant| instant.as_ref().map(millis)).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<Option<SystemTime>>, D::Error> {
            Ok(Written::<Option<i64>>::deserialize(deserializer)?.map(|instant| instant.map(from_millis)))
        }
    }

    pub mod duration {
        use super::*;
        pub fn serialize<S: Serializer>(duration: &Written<Duration>, serializer: S) -> Result<S::Ok, S::Error> {
            duration.as_ref().map(|duration| duration.as_millis() as u64).serialize(serializer)
        }
        pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Written<Duration>, D::Error> {
            Ok(Written::<u64>::deserialize(deserializer)?.map(Duration::from_millis))
        }
    }
}

/// `Score`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Score {
    #[serde(rename = "metadata")]
    pub metadata: Written<Metadata>,
    #[serde(rename = "parts")]
    pub parts: Written<Vec<Written<Part>>>,
    #[serde(rename = "sequence")]
    pub sequence: Written<Vec<Written<SequenceEntry>>>,
    #[serde(rename = "presets")]
    pub presets: Written<Vec<Written<Preset>>>,
    #[serde(rename = "score")]
    pub score: Written<String>,
    #[serde(rename = "unconverted")]
    pub unconverted: Written<Vec<Written<String>>>,
}

/// `Metadata`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Metadata {
    #[serde(rename = "title")]
    pub title: Written<String>,
    #[serde(rename = "subtitle")]
    pub subtitle: Written<String>,
    #[serde(rename = "author")]
    pub author: Written<String>,
    #[serde(rename = "styles")]
    pub styles: Written<Styles>,
    #[serde(rename = "height")]
    pub height: Written<Length>,
    #[serde(rename = "measures")]
    pub measures: Written<Measures>,
    #[serde(rename = "numberWidth")]
    pub number_width: Written<Length>,
    #[serde(rename = "columns")]
    pub columns: Written<Columns>,
    #[serde(rename = "labelWidth")]
    pub label_width: Written<Length>,
    #[serde(rename = "margin")]
    pub margin: Written<Length>,
    #[serde(rename = "size")]
    pub size: Written<Length>,
    #[serde(rename = "merging")]
    pub merging: Written<Merging>,
    #[serde(rename = "resting")]
    pub resting: Written<Visibility>,
    #[serde(rename = "dividers")]
    pub dividers: Written<Visibility>,
    #[serde(rename = "pinyin")]
    pub pinyin: Written<Visibility>,
    #[serde(rename = "offset")]
    pub offset: Written<Offset>,
    #[serde(rename = "texts")]
    pub texts: Written<Vec<Written<String>>>,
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
        count: Written<u64>,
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
        count: Written<u64>,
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
        count: Written<u64>,
    },
}

/// `Merging`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Merging {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "merge")]
    Merge,
    #[serde(rename = "separate")]
    Separate,
}

/// `Visibility`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Visibility {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "hide")]
    Hide,
}

/// `Offset`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Offset {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "by")]
    By {
        #[serde(rename = "x")]
        x: Written<i64>,
        #[serde(rename = "y")]
        y: Written<i64>,
    },
}

/// `Style`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Style {
    #[serde(rename = "size")]
    pub size: Written<Length>,
    #[serde(rename = "horizontal")]
    pub horizontal: Written<Length>,
    #[serde(rename = "vertical")]
    pub vertical: Written<Length>,
    #[serde(rename = "weight")]
    pub weight: Written<FontWeight>,
    #[serde(rename = "slant")]
    pub slant: Written<FontStyle>,
    #[serde(rename = "underline")]
    pub underline: Written<Visibility>,
    #[serde(rename = "family")]
    pub family: Written<FontFamily>,
}

/// `Styles`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Styles {
    #[serde(rename = "title")]
    pub title: Written<Style>,
    #[serde(rename = "subtitle")]
    pub subtitle: Written<Style>,
    #[serde(rename = "author")]
    pub author: Written<Style>,
    #[serde(rename = "sequence")]
    pub sequence: Written<Style>,
    #[serde(rename = "partLegend")]
    pub part_legend: Written<Style>,
    #[serde(rename = "measureNumber")]
    pub measure_number: Written<Style>,
    #[serde(rename = "sectionLabel")]
    pub section_label: Written<Style>,
    #[serde(rename = "partLabel")]
    pub part_label: Written<Style>,
    #[serde(rename = "pageNumber")]
    pub page_number: Written<Style>,
    #[serde(rename = "runningTitle")]
    pub running_title: Written<Style>,
    #[serde(rename = "lyrics")]
    pub lyrics: Written<Style>,
    #[serde(rename = "notes")]
    pub notes: Written<Style>,
    #[serde(rename = "chords")]
    pub chords: Written<Style>,
    #[serde(rename = "noteDash")]
    pub note_dash: Written<Style>,
    #[serde(rename = "dynamics")]
    pub dynamics: Written<Style>,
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

/// `Notation`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Notation {
    #[serde(rename = "unset")]
    Unset,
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

/// `Preset settings`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PresetSettings {
    #[serde(rename = "visibleParts")]
    pub visible_parts: Written<Vec<Written<String>>>,
    #[serde(rename = "soloedParts")]
    pub soloed_parts: Written<Vec<Written<String>>>,
    #[serde(rename = "notation")]
    pub notation: Written<Notation>,
}

/// `Preset`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Preset {
    #[serde(rename = "preset with")]
    PresetWith {
        #[serde(rename = "name")]
        name: Written<String>,
        #[serde(rename = "settings")]
        settings: Written<PresetSettings>,
    },
    #[serde(rename = "preset with overriding")]
    PresetWithOverriding {
        #[serde(rename = "name")]
        name: Written<String>,
        #[serde(rename = "settings")]
        settings: Written<PresetSettings>,
        #[serde(rename = "metadata")]
        metadata: Written<Metadata>,
    },
}

/// `Part`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Part {
    #[serde(rename = "display kind")]
    DisplayKind {
        #[serde(rename = "display")]
        display: Written<String>,
        #[serde(rename = "kindField")]
        kind: Written<PartKind>,
    },
    #[serde(rename = "with")]
    With {
        #[serde(rename = "display")]
        display: Written<String>,
        #[serde(rename = "kindField")]
        kind: Written<PartKind>,
        #[serde(rename = "options")]
        options: Written<PartOptions>,
    },
    #[serde(rename = "as")]
    As {
        #[serde(rename = "display")]
        display: Written<String>,
        #[serde(rename = "abbreviation")]
        abbreviation: Written<String>,
        #[serde(rename = "kindField")]
        kind: Written<PartKind>,
    },
    #[serde(rename = "as with")]
    AsWith {
        #[serde(rename = "display")]
        display: Written<String>,
        #[serde(rename = "abbreviation")]
        abbreviation: Written<String>,
        #[serde(rename = "kindField")]
        kind: Written<PartKind>,
        #[serde(rename = "options")]
        options: Written<PartOptions>,
    },
    #[serde(rename = "could not convert")]
    CouldNotConvert {
        #[serde(rename = "text")]
        text: Written<String>,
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
        target: Written<String>,
    },
    #[serde(rename = "lyrics")]
    Lyrics {
        #[serde(rename = "targets")]
        targets: Written<Vec<Written<String>>>,
    },
}

/// `Percentage`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Percentage {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "percent")]
    Percent {
        #[serde(rename = "level")]
        level: Written<u64>,
    },
}

/// `Part options`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PartOptions {
    #[serde(rename = "instrument")]
    pub instrument: Written<String>,
    #[serde(rename = "lowest")]
    pub lowest: Written<String>,
    #[serde(rename = "highest")]
    pub highest: Written<String>,
    #[serde(rename = "sound")]
    pub sound: Written<Sound>,
    #[serde(rename = "drum")]
    pub drum: Written<Drum>,
    #[serde(rename = "volume")]
    pub volume: Written<Percentage>,
    #[serde(rename = "octave")]
    pub octave: Written<i64>,
}

/// `Sound`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Sound {
    #[serde(rename = "unset")]
    Unset,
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
    #[serde(rename = "unset")]
    Unset,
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

/// `Line choice`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "line")]
pub struct LineChoice {
    #[serde(rename = "part")]
    pub part: Written<String>,
    #[serde(rename = "line")]
    pub line: Written<u64>,
}

/// `Parts played`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum PartsPlayed {
    #[serde(rename = "every part")]
    EveryPart,
    #[serde(rename = "without")]
    Without {
        #[serde(rename = "parts")]
        parts: Written<Vec<Written<String>>>,
    },
    #[serde(rename = "with only")]
    WithOnly {
        #[serde(rename = "parts")]
        parts: Written<Vec<Written<String>>>,
    },
}

/// `Playing`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Playing {
    #[serde(rename = "lines")]
    pub lines: Written<Vec<Written<LineChoice>>>,
    #[serde(rename = "parts")]
    pub parts: Written<PartsPlayed>,
    #[serde(rename = "changes")]
    pub changes: Written<SectionChanges>,
}

/// `Section changes`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SectionChanges {
    #[serde(rename = "annotation")]
    pub annotation: Written<String>,
    #[serde(rename = "label")]
    pub label: Written<String>,
    #[serde(rename = "speed")]
    pub speed: Written<Speed>,
    #[serde(rename = "tempo")]
    pub tempo: Written<String>,
    #[serde(rename = "key")]
    pub key: Written<KeyChange>,
    #[serde(rename = "barLine")]
    pub bar_line: Written<BarLine>,
    #[serde(rename = "breaking")]
    pub breaking: Written<SystemBreak>,
    #[serde(rename = "merging")]
    pub merging: Written<Merging>,
    #[serde(rename = "resting")]
    pub resting: Written<Visibility>,
}

/// `Speed`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Speed {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "beats per minute")]
    BeatsPerMinute {
        #[serde(rename = "count")]
        count: Written<u64>,
    },
}

/// `Key change`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum KeyChange {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "to")]
    To {
        #[serde(rename = "name")]
        name: Written<String>,
    },
    #[serde(rename = "shifted by")]
    ShiftedBy {
        #[serde(rename = "semitones")]
        semitones: Written<i64>,
    },
}

/// `Bar line`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum BarLine {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "single")]
    Single,
    #[serde(rename = "double")]
    Double,
    #[serde(rename = "final")]
    Final,
}

/// `System break`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum SystemBreak {
    #[serde(rename = "unset")]
    Unset,
    #[serde(rename = "start a new system")]
    StartANewSystem,
    #[serde(rename = "stay on the same system")]
    StayOnTheSameSystem,
}

/// `Sequence entry`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "play")]
pub struct SequenceEntry {
    #[serde(rename = "label")]
    pub label: Written<String>,
    #[serde(rename = "playing")]
    pub playing: Written<Playing>,
}

/// The schema's files, each its path and text.
const FILES: &[(&str, &str)] = &[
    ("config/examples/poentaro.schema.anyx", r#"## A Poentaro score, ported from Poentaro's
## `crates/poentaro-grammar/poentaro.grammar.anyx` (master, 2026-12-17).
## Its notes stay in their own notation, in a raw string. A setting left
## `unset` is Poentaro's default in the metadata, and the metadata's value
## in a preset.

ROOT Score,

Score : Type = ⁽RECORD {
    metadata (Metadata = {}),
    parts (List of (Part) = []),
    sequence (List of (Sequence entry) = []),
    presets (List of (Preset) = []),
    score (Text = ""),
    ## Text the converter from the old syntax kept because it could not read it.
    could not convert (unconverted : List of (Text) = []),
    ## Never written: the checker fills it in, and reports each problem left.
    (
        checked : (
            (
                [
                    wrong part names in (
                        (part names in all of ⁽parts) joined with (part names in all of ⁽sequence)₎
                            joined with ⁽part names in all of ⁽presets
                    ) among ⁽parts,
                    volumes over 100 percent in ⁽parts,
                    problems in ⁽metadata,
                    problems in all of the entries ⁽sequence,
                    problems in all of the presets ⁽presets,
                ] : List of ⁽List of ⁽Problem
            ) joined together
        ) are none
            = obviously
    ),
},

## ── metadata ─────────────────────────────────────────────────────────────

## A title, subtitle or author left out is unset; `""` is an empty one.
Metadata : Type = ⁽RECORD {
    title (Text = ""),
    subtitle (Text = ""),
    author (Text = ""),
    ## How each kind of text is drawn.
    styles (Styles = {}),
    ## The height of a row. A font size a style leaves unset is worked out
    ## from it.
    row height (height : Length = unset),
    at most (measures : Measures = unset) per system,
    note number width (number width : Length = unset),
    parts list in (columns : Columns = unset),
    part label width (label width : Length = unset),
    page margin (margin : Length = unset),
    dynamics font size (size : Length = unset),
    ## Whether measures that are the same in several parts are drawn once.
    (merging : Merging = unset) duplicate measures across parts,
    (resting : Visibility = unset) resting parts,
    (dividers : Visibility = unset) system dividers,
    ## Whether Chinese lyrics show how they are read.
    (Visibility = unset) pinyin,
    ## How far the directives above a row move, across and down, in points.
    directive row offset (offset : Offset = unset),
    ## Text the converter from the old syntax kept because it could not read it.
    could not convert (texts : List of (Text) = []),
},

DATA Length WITH [unset, (count : Natural) points],

DATA Measures WITH [unset, (count : Natural) measures],

DATA Columns WITH [unset, (count : Natural) columns],

DATA Merging WITH [unset, merge, separate],

DATA Visibility WITH [unset, show, hide],

DATA Offset WITH [unset, (x : Integer) by (y : Integer)],

## A setting left unset is Poentaro's default for that kind of text, as
## Poentaro works it out (`src/grouper`, 2026-12-04):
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
Style : Type = ⁽RECORD {
    font size (size : Length = unset),
    horizontal padding (horizontal : Length = unset),
    vertical padding (vertical : Length = unset),
    (weight : Font weight = unset),
    (slant : Font style = unset),
    (Visibility = unset) underline,
    (family : Font family = unset),
},

## Each kind of text's style, as in `styles { title { font size (32
## points) }, lyrics { (sans serif) } }`.
Styles : Type = ⁽RECORD {
    title (Style = {}),
    subtitle (Style = {}),
    author (Style = {}),
    sequence (Style = {}),
    part legend (Style = {}),
    measure number (Style = {}),
    section label (Style = {}),
    part label (Style = {}),
    page number (Style = {}),
    running title (Style = {}),
    lyrics (Style = {}),
    notes (Style = {}),
    chords (Style = {}),
    note dash (Style = {}),
    dynamics (Style = {}),
},

DATA Font weight WITH [unset, regular, bold],

DATA Font style WITH [unset, upright, italic],

DATA Font family WITH [unset, serif, sans serif, monospace],

## ── presets ──────────────────────────────────────────────────────────────

DATA Notation WITH [unset, numbered, violin, cello, abc, guitar, harmonica],

## What a preset changes, as in `{ visible parts ["A", "w"], notation
## (guitar) }`. A setting left out, or an empty list, is left as it is.
Preset settings : Type = ⁽RECORD {
    visible parts (List of (Text) = []),
    soloed parts (List of (Text) = []),
    notation (Notation = unset),
},

DATA Preset WITH [
    preset (name : Text) with (settings : Preset settings),
    ## A preset that also changes some of the score's metadata.
    preset (name : Text) with (settings : Preset settings) overriding (metadata : Metadata),
],

## ── parts ────────────────────────────────────────────────────────────────

## A part's options are only those that differ from Poentaro's.
DATA Part WITH [
    display : Text₎ (kind : Part kind),
    display : Text₎ (kind : Part kind) with (options : Part options),
    display : Text₎ as (abbreviation : Text) (kind : Part kind),
    display : Text₎ as (abbreviation : Text) (kind : Part kind) with (options : Part options),
    could not convert ⁽text : Text,
],

DATA Part kind WITH [
    notes,
    chords,
    percussion,
    follow ⁽target : Text,
    lyrics ⁽targets : List of ⁽Text,
],

DATA Percentage WITH [unset, (level : Natural) percent],

## A part's options, as in `{ sound (violin), volume (80 percent) }`. An
## option left out, `""` or `unset`, is Poentaro's, or, on a `follow`
## part, its target's: so `octave 0` is not the same as no octave.
Part options : Type = ⁽RECORD {
    instrument (Text = ""),
    range from (lowest : Text = "") to (highest : Text = ""),
    sound (Sound = unset),
    drum (Drum = unset),
    volume (Percentage = unset),
    octave (Integer = 0),
},

## A part's sound: a sung Chimera voice, which sings the part's lyrics, or
## a General MIDI program, by its name in General MIDI's order, from
## `acoustic grand piano` (program 0) to `gunshot` (127). A number in a
## name is spelled out, and what General MIDI puts in parentheses is part
## of the name: `acoustic guitar nylon`, `square lead`, `rain effect`.
DATA Sound WITH [
    unset,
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
    unset,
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

DATA Line choice WITH [(part : Text) line (line : Natural)],

## Which parts a section is played with.
DATA Parts played WITH [
    every part,
    without ⁽parts : List of ⁽Text,
    with only ⁽parts : List of ⁽Text,
],

## How a section is played; each field left out plays it as written.
Playing : Type = ⁽RECORD {
    ## Which line of each named part to sing, as in `["w" line 2]`.
    with lines (lines : List of (Line choice) = []),
    (parts : Parts played = every part),
    ## What this time through changes, as if written on the section's first
    ## measure; a bar line, on its last.
    changing (changes : Section changes = {}),
},

## A change left out, `""` or `unset`, plays the section as written.
Section changes : Type = ⁽RECORD {
    annotation (Text = ""),
    label (Text = ""),
    at (speed : Speed = unset),
    ## A change of tempo as a score writes it: `"rit:80/8"`.
    tempo (Text = ""),
    key (Key change = unset),
    bar line (Bar line = unset),
    (breaking : System break = unset),
    (merging : Merging = unset) duplicate measures across parts,
    (resting : Visibility = unset) resting parts,
},

DATA Speed WITH [unset, (count : Natural) beats per minute],

## `key (to "Bb4")`, or `key (shifted by -2)` semitones from the key before.
DATA Key change WITH [unset, to (name : Text), shifted by (semitones : Integer)],

DATA Bar line WITH [unset, single, double, final],

DATA System break WITH [unset, start a new system, stay on the same system],

## A section played, as in `play "Verse" { with lines ["w" line 2],
## (with only ["S", "w"]), changing { key (shifted by 2) } }`, or `play
## "Verse" {}` to play it as written.
DATA Sequence entry WITH [play (label : Text) (playing : Playing)],

## ── constraints ──────────────────────────────────────────────────────────

## What a score can get wrong, each written as its message.
DATA Problem WITH [
    (name : Text) is not a part,
    volume (level : Natural) percent is over (limit : Natural) percent,
    (setting : Text) must not be zero,
],

DATA (problems : List of ⁽Problem) are none WITH [obviously : [] are none],

wrong part names in (names : List of ⁽Text) among (parts : List of ⁽Part) : List of (Problem)
    = ⁽names₎
        keeping only (
            LAMBDA name = not ⁽parts₎ has one where ⁽LAMBDA part = (names of ⁽part) includes ⁽name
        )₎
        each turned into ⁽LAMBDA name = (name) is not a part,

names of (part : Part) : List of (Text) = ⁽MATCH part WITH [
    WHEN (display) (kind) THEN [display],
    WHEN (display) (kind) with (options) THEN [display],
    WHEN (display) as (abbreviation) (kind) THEN [display, abbreviation],
    WHEN (display) as (abbreviation) (kind) with (options) THEN [display, abbreviation],
    WHEN could not convert (text) THEN [],
],

part names in (part : Part) : List of (Text) = ⁽MATCH part WITH [
    WHEN (display) (kind) THEN parts named by ⁽kind,
    WHEN (display) (kind) with (options) THEN parts named by ⁽kind,
    WHEN (display) as (abbreviation) (kind) THEN parts named by ⁽kind,
    WHEN (display) as (abbreviation) (kind) with (options) THEN parts named by ⁽kind,
    WHEN could not convert (text) THEN [],
],

parts named by (kind : Part kind) : List of (Text) = ⁽MATCH kind WITH [
    WHEN follow (target) THEN [target],
    WHEN lyrics (targets) THEN targets,
    WHEN other THEN [],
],

part names in (entry : Sequence entry) : List of (Text) = ⁽MATCH entry WITH [
    WHEN play (label) { with lines (lines), (parts), ETC } THEN (parts chosen in ⁽lines) joined with ⁽MATCH parts WITH [
        WHEN every part THEN [],
        WHEN without (named) THEN named,
        WHEN with only (named) THEN named,
    ],
],

settings of (preset : Preset) : Preset settings = ⁽MATCH preset WITH [
    WHEN preset (name) with (settings) THEN settings,
    WHEN preset (name) with (settings) overriding (metadata) THEN settings,
],

part names in (preset : Preset) : List of (Text)
    = ⁽LET { visible parts ⁽visible, soloed parts ⁽soloed, ETC } BE (settings of ⁽preset)
        IN (visible) joined with ⁽soloed,

parts chosen in (lines : List of ⁽Line choice) : List of (Text)
    = (lines) each as (Text) by ⁽LAMBDA line = ⁽MATCH line WITH [
        WHEN (part) line (number) THEN part,
    ],

part names in all of (parts : List of ⁽Part) : List of (Text) = ⁽parts₎
    each turned into (LAMBDA part = part names in ⁽part)₎
    joined together,

part names in all of (entries : List of ⁽Sequence entry) : List of (Text) = ⁽entries₎
    each turned into (LAMBDA entry = part names in ⁽entry)₎
    joined together,

part names in all of (presets : List of ⁽Preset) : List of (Text) = ⁽presets₎
    each turned into (LAMBDA preset = part names in ⁽preset)₎
    joined together,

volumes over (limit : Natural) percent in (parts : List of ⁽Part) : List of (Problem)
    = ⁽parts₎
        each as (List of ⁽Problem) by (
            LAMBDA part = ⁽MATCH part WITH [
                WHEN (display) (kind) with (options)
                    THEN volumes over (limit) percent among ⁽options,
                WHEN (display) as (abbreviation) (kind) with (options)
                    THEN volumes over (limit) percent among ⁽options,
                WHEN other THEN [],
            ]
        )₎
        joined together,

volumes over (limit : Natural) percent among (options : Part options) : List of (Problem)
    = ⁽LET { volume ⁽volume, ETC } BE options IN ⁽MATCH volume WITH [
        WHEN unset THEN [],
        WHEN (level) percent THEN ⁽IF level <= limit THEN [] ELSE [
            volume (level) percent is over (limit) percent,
        ],
    ],

## ── sizes that aren't zero ──────────────────────────────────────────────

problems in (metadata : Metadata) : List of (Problem) = ⁽LET {
    title ⁽title,
    subtitle ⁽subtitle,
    author ⁽author,
    styles ⁽styles,
    row height ⁽height,
    at most (measures) per system,
    note number width ⁽number width,
    parts list in ⁽columns,
    part label width ⁽label width,
    page margin ⁽margin,
    dynamics font size ⁽dynamics size,
    ETC,
} BE metadata
    IN (
        [
            problems of "row height" at ⁽height,
            problems of "measures per system" at ⁽measures,
            problems of "parts list columns" at ⁽columns,
            problems of "dynamics font size" at ⁽dynamics size,
            problems in each of the styles ⁽styles,
        ] : List of ⁽List of ⁽Problem
    ) joined together,

problems in all of the presets (presets : List of ⁽Preset) : List of (Problem)
    = (
        presets₎
            each as (List of ⁽Problem) by (
                LAMBDA preset = ⁽MATCH preset WITH [
                    WHEN preset (name) with (settings) overriding (metadata)
                        THEN problems in ⁽metadata,
                    WHEN other THEN [],
                ]
            )
    ) joined together,

problems in all of the entries (entries : List of ⁽Sequence entry) : List of (Problem) = ⁽entries₎
    each as (List of ⁽Problem) by (
        LAMBDA entry = ⁽MATCH entry WITH [
            WHEN play (label) { with lines (lines), (parts), changing { at (speed), ETC } }
                THEN problems of "beats per minute" at ⁽speed,
        ]
    )₎
    joined together,

problems of (setting : Text) at (speed : Speed) : List of (Problem)
    = ⁽MATCH speed WITH [
        WHEN unset THEN [],
        WHEN (count) beats per minute THEN problems of (setting) counting ⁽count,
    ],

problems in each of the styles (styles : Styles) : List of (Problem) = ⁽LET {
    title ⁽title style,
    subtitle ⁽subtitle style,
    author ⁽author style,
    sequence ⁽sequence style,
    part legend ⁽part legend style,
    measure number ⁽measure number style,
    section label ⁽section label style,
    part label ⁽part label style,
    page number ⁽page number style,
    running title ⁽running title style,
    lyrics ⁽lyrics style,
    notes ⁽notes style,
    chords ⁽chords style,
    note dash ⁽note dash style,
    dynamics ⁽dynamics style,
} BE styles
    IN (
        [
            problems in the style ⁽title style,
            problems in the style ⁽subtitle style,
            problems in the style ⁽author style,
            problems in the style ⁽sequence style,
            problems in the style ⁽part legend style,
            problems in the style ⁽measure number style,
            problems in the style ⁽section label style,
            problems in the style ⁽part label style,
            problems in the style ⁽page number style,
            problems in the style ⁽running title style,
            problems in the style ⁽lyrics style,
            problems in the style ⁽notes style,
            problems in the style ⁽chords style,
            problems in the style ⁽note dash style,
            problems in the style ⁽dynamics style,
        ] : List of ⁽List of ⁽Problem
    ) joined together,

problems in the style (style : Style) : List of (Problem) = ⁽LET { font size ⁽size, ETC } BE style
    IN problems of "font size" at ⁽size,

problems of (setting : Text) at (length : Length) : List of (Problem)
    = ⁽MATCH length WITH [
        WHEN unset THEN [],
        WHEN (count) points THEN problems of (setting) counting ⁽count,
    ],

problems of (setting : Text) at (measures : Measures) : List of (Problem)
    = ⁽MATCH measures WITH [
        WHEN unset THEN [],
        WHEN (count) measures THEN problems of (setting) counting ⁽count,
    ],

problems of (setting : Text) at (columns : Columns) : List of (Problem)
    = ⁽MATCH columns WITH [
        WHEN unset THEN [],
        WHEN (count) columns THEN problems of (setting) counting ⁽count,
    ],

problems of (setting : Text) counting (count : Natural) : List of (Problem)
    = ⁽IF count <= 0 THEN [setting₎ must not be zero] ELSE [],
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
/// constraints included, with every default filled in, and each part saying
/// where it is written. Each problem renders as `path:line:column: message`.
pub fn read(source: &str) -> Result<Score, Vec<anyx_config::Problem>> {
    SCHEMA.with(|schema| schema.read(source))
}
