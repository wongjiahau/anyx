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
        #[serde(rename = "height")]
        height: Points,
    },
    #[serde(rename = "max measures per system")]
    MaxMeasuresPerSystem {
        #[serde(rename = "measures")]
        measures: u64,
    },
    #[serde(rename = "note number width")]
    NoteNumberWidth {
        #[serde(rename = "width")]
        width: Points,
    },
    #[serde(rename = "parts list columns")]
    PartsListColumns {
        #[serde(rename = "columns")]
        columns: u64,
    },
    #[serde(rename = "part label width")]
    PartLabelWidth {
        #[serde(rename = "width")]
        width: Points,
    },
    #[serde(rename = "page margin")]
    PageMargin {
        #[serde(rename = "margin")]
        margin: Points,
    },
    #[serde(rename = "dynamics font size")]
    DynamicsFontSize {
        #[serde(rename = "size")]
        size: Points,
    },
    #[serde(rename = "duplicate measures across parts")]
    DuplicateMeasuresAcrossParts {
        #[serde(rename = "merging")]
        merging: Merging,
    },
    #[serde(rename = "resting parts")]
    RestingParts {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
    #[serde(rename = "system dividers")]
    SystemDividers {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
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

/// `Visibility`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum Visibility {
    #[serde(rename = "show")]
    Show,
    #[serde(rename = "hide")]
    Hide,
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

/// `Style setting`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum StyleSetting {
    #[serde(rename = "font size")]
    FontSize {
        #[serde(rename = "size")]
        size: Points,
    },
    #[serde(rename = "horizontal padding")]
    HorizontalPadding {
        #[serde(rename = "padding")]
        padding: Points,
    },
    #[serde(rename = "vertical padding")]
    VerticalPadding {
        #[serde(rename = "padding")]
        padding: Points,
    },
    #[serde(rename = "font weight")]
    FontWeight {
        #[serde(rename = "weight")]
        weight: FontWeight,
    },
    #[serde(rename = "font style")]
    FontStyle {
        #[serde(rename = "style")]
        style: FontStyle,
    },
    #[serde(rename = "underline")]
    Underline {
        #[serde(rename = "visibility")]
        visibility: Visibility,
    },
    #[serde(rename = "font family")]
    FontFamily {
        #[serde(rename = "family")]
        family: FontFamily,
    },
}

/// `Font weight`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontWeight {
    #[serde(rename = "regular")]
    Regular,
    #[serde(rename = "bold")]
    Bold,
}

/// `Font style`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontStyle {
    #[serde(rename = "upright")]
    Upright,
    #[serde(rename = "italic")]
    Italic,
}

/// `Font family`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind")]
pub enum FontFamily {
    #[serde(rename = "serif")]
    Serif,
    #[serde(rename = "sans serif")]
    SansSerif,
    #[serde(rename = "monospace")]
    Monospace,
}

/// `Points`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename = "points")]
pub struct Points {
    #[serde(rename = "count")]
    pub count: u64,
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
## in a raw string. It keeps the grammar's spelling where the core allows:
## settings a score may leave out, which are all of the metadata, a part's
## options and a style's, are lists of constructors, so a preset can hold
## the same settings to override. What a list can't say, `checked` does:
## no setting is set twice, and no size or count is zero.

ROOT Score,

RECORD Score WITH {
    metadata (metadata : List of ⁽Metadata setting) DEFAULT metadata [],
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
            problems in all of ⁽metadata,
            problems in all of the presets ⁽presets,
        ] : List of (List of (Problem))) joined together
    ) are none₎
        DEFAULT obviously,
},

## ── metadata ─────────────────────────────────────────────────────────────

DATA Metadata setting WITH [
    title ⁽text : Text,
    subtitle ⁽text : Text,
    author ⁽text : Text,
    title style ⁽style : List of ⁽Style setting,
    subtitle style ⁽style : List of ⁽Style setting,
    author style ⁽style : List of ⁽Style setting,
    sequence style ⁽style : List of ⁽Style setting,
    part legend style ⁽style : List of ⁽Style setting,
    measure number style ⁽style : List of ⁽Style setting,
    section label style ⁽style : List of ⁽Style setting,
    part label style ⁽style : List of ⁽Style setting,
    page number style ⁽style : List of ⁽Style setting,
    running title style ⁽style : List of ⁽Style setting,
    lyrics style ⁽style : List of ⁽Style setting,
    notes style ⁽style : List of ⁽Style setting,
    chords style ⁽style : List of ⁽Style setting,
    note dash style ⁽style : List of ⁽Style setting,
    dynamics style ⁽style : List of ⁽Style setting,
    ## The height of a row. A font size a style leaves out is worked out
    ## from it.
    row height (height : Points),
    max measures per system (measures : Natural),
    note number width (width : Points),
    parts list columns (columns : Natural),
    part label width (width : Points),
    page margin (margin : Points),
    dynamics font size (size : Points),
    ## `(merge) duplicate measures across parts`.
    (merging : Merging) duplicate measures across parts,
    ## `(hide) resting parts`, `(show) system dividers`.
    (visibility : Visibility) resting parts,
    (visibility : Visibility) system dividers,
    ## How far the directives above a row move, in points.
    directive row offset (x : Integer) ⁽y : Integer,
    could not convert ⁽text : Text,
],

## How one kind of text looks:
## `title style [font size (32 points), (bold) font weight]`.
## Each setting is set at most once, and one left out is Poentaro's default
## for that kind, as Poentaro works it out (`src/grouper`, 2026-12-04):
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
## Whether something on the page is drawn.
DATA Visibility WITH [show, hide],

## Whether measures that are the same in several parts are drawn once.
DATA Merging WITH [merge, separate],

DATA Style setting WITH [
    font size (size : Points),
    horizontal padding (padding : Points),
    vertical padding (padding : Points),
    (weight : Font weight) font weight,
    (style : Font style) font style,
    (visibility : Visibility) underline,
    (family : Font family) font family,
],

DATA Font weight WITH [regular, bold],

DATA Font style WITH [upright, italic],

DATA Font family WITH [serif, sans serif, monospace],

## A length on the page: `12 points`.
DATA Points WITH [(count : Natural) points],

## ── presets ──────────────────────────────────────────────────────────────

## A preset's own settings, and the metadata it overrides.
DATA Preset WITH [
    preset (name : Text) with (settings : List of ⁽Preset setting) [
        overriding (metadata : List of ⁽Metadata setting) DEFAULT overriding [],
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
    ## `"bold" is set more than once in "title style"`.
    (setting : Text) is set more than once in (place : Text),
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

## ── settings set once, and sizes that aren't zero ────────────────────────

## Each name in `names` that a later one repeats, once.
FUNCTION names repeated in (names : List of (Text)) : List of (Text) = ⁽MATCH names WITH [
    WHEN empty list of (item) THEN [],
    WHEN list of (item) starting (first) then (rest) THEN ⁽LET (later) BE (names repeated in (rest)) IN ⁽IF
        ((rest) includes (first)) and (not ((later) includes (first)))
        THEN (([first] : List of (Text)) joined with (later))
        ELSE later,
],

## The problems in a score's metadata, or a preset's: a setting set more
## than once, and each setting's own.
FUNCTION problems in all of (metadata : List of (Metadata setting)) : List of (Problem) = ⁽(
    (names repeated in (((metadata) each as (List of (Text)) by (LAMBDA setting = names set by (setting))) joined together))
        each turned into (LAMBDA name = (name) is set more than once in "metadata")
) joined with (((metadata) each as (List of (Problem)) by (LAMBDA setting = problems in (setting))) joined together),

FUNCTION problems in all of the presets (presets : List of (Preset)) : List of (Problem) =
    ((presets) each as (List of (Problem)) by (LAMBDA preset = ⁽MATCH preset WITH [
        WHEN preset (name) with (settings) overriding (metadata) THEN problems in all of (metadata),
    ])) joined together,

## The setting a metadata setting sets, by its name: none for text the
## converter kept.
FUNCTION names set by (setting : Metadata setting) : List of (Text) = ⁽MATCH setting WITH [
    WHEN title (text) THEN ["title"],
    WHEN subtitle (text) THEN ["subtitle"],
    WHEN author (text) THEN ["author"],
    WHEN title style (style) THEN ["title style"],
    WHEN subtitle style (style) THEN ["subtitle style"],
    WHEN author style (style) THEN ["author style"],
    WHEN sequence style (style) THEN ["sequence style"],
    WHEN part legend style (style) THEN ["part legend style"],
    WHEN measure number style (style) THEN ["measure number style"],
    WHEN section label style (style) THEN ["section label style"],
    WHEN part label style (style) THEN ["part label style"],
    WHEN page number style (style) THEN ["page number style"],
    WHEN running title style (style) THEN ["running title style"],
    WHEN lyrics style (style) THEN ["lyrics style"],
    WHEN notes style (style) THEN ["notes style"],
    WHEN chords style (style) THEN ["chords style"],
    WHEN note dash style (style) THEN ["note dash style"],
    WHEN dynamics style (style) THEN ["dynamics style"],
    WHEN row height (height) THEN ["row height"],
    WHEN max measures per system (measures) THEN ["max measures per system"],
    WHEN note number width (width) THEN ["note number width"],
    WHEN parts list columns (columns) THEN ["parts list columns"],
    WHEN part label width (width) THEN ["part label width"],
    WHEN page margin (margin) THEN ["page margin"],
    WHEN dynamics font size (size) THEN ["dynamics font size"],
    WHEN (merging) duplicate measures across parts THEN ["duplicate measures across parts"],
    WHEN (visibility) resting parts THEN ["resting parts"],
    WHEN (visibility) system dividers THEN ["system dividers"],
    WHEN directive row offset (x) (y) THEN ["directive row offset"],
    WHEN could not convert (text) THEN [],
],

## A metadata setting's own problems: a zero where a size or a count must
## be more, and a style's.
FUNCTION problems in (setting : Metadata setting) : List of (Problem) = ⁽MATCH setting WITH [
    WHEN row height ((count) points) THEN problems of "row height" set to (count),
    WHEN max measures per system (measures) THEN problems of "max measures per system" set to (measures),
    WHEN parts list columns (columns) THEN problems of "parts list columns" set to (columns),
    WHEN dynamics font size ((count) points) THEN problems of "dynamics font size" set to (count),
    WHEN other THEN problems in (style of (other)) as (names set by (other)),
],

## The style a metadata setting sets, or none.
FUNCTION style of (setting : Metadata setting) : List of (Style setting) = ⁽MATCH setting WITH [
    WHEN title style (style) THEN style,
    WHEN subtitle style (style) THEN style,
    WHEN author style (style) THEN style,
    WHEN sequence style (style) THEN style,
    WHEN part legend style (style) THEN style,
    WHEN measure number style (style) THEN style,
    WHEN section label style (style) THEN style,
    WHEN part label style (style) THEN style,
    WHEN page number style (style) THEN style,
    WHEN running title style (style) THEN style,
    WHEN lyrics style (style) THEN style,
    WHEN notes style (style) THEN style,
    WHEN chords style (style) THEN style,
    WHEN note dash style (style) THEN style,
    WHEN dynamics style (style) THEN style,
    WHEN other THEN [],
],

## A style's problems, named by `places`, the style's name: a setting set
## more than once, and a zero font size.
FUNCTION problems in (style : List of (Style setting)) as (places : List of (Text)) : List of (Problem) =
    ((places) each as (List of (Problem)) by (LAMBDA place = ⁽(
        (names repeated in ((style) each turned into (LAMBDA setting = setting set by (setting))))
            each turned into (LAMBDA name = (name) is set more than once in (place))
    ) joined with (((style) each as (List of (Problem)) by (LAMBDA setting = ⁽MATCH setting WITH [
        WHEN font size ((count) points) THEN problems of "font size" set to (count),
        WHEN other THEN [],
    ])) joined together))) joined together,

## The setting a style setting sets: `(bold) font weight` and
## `(regular) font weight` both set "font weight".
FUNCTION setting set by (setting : Style setting) : Text = ⁽MATCH setting WITH [
    WHEN font size (size) THEN "font size",
    WHEN horizontal padding (padding) THEN "horizontal padding",
    WHEN vertical padding (padding) THEN "vertical padding",
    WHEN (weight) font weight THEN "font weight",
    WHEN (style) font style THEN "font style",
    WHEN (visibility) underline THEN "underline",
    WHEN (family) font family THEN "font family",
],

## None, unless `number` is zero.
FUNCTION problems of (setting : Text) set to (number : Natural) : List of (Problem) =
    ⁽IF (number) <= 0 THEN [(setting) must not be zero] ELSE [],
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
