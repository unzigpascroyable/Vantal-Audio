use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EffectType {
    Stutter,
    Throw,
    Deep,
    High,
    Chop,
    Dirt,
    Phone,
    Doubler,
    TapeStop,
    Reverse,
    BackVerb,
    Underwater,
    Halftime,
    TapeStart,
    Harmonies,
    Glitch,
    Formant,
    Shimmer,
    Freeze,
    Riser,
    Spinback,
    Granular,
    Orbit,
    Flanger,
    Delay,
    Chorus,
    Tremolo,
}

impl EffectType {
    pub const ALL: [EffectType; 27] = [
        EffectType::Stutter,
        EffectType::Throw,
        EffectType::Deep,
        EffectType::High,
        EffectType::Chop,
        EffectType::Dirt,
        EffectType::Phone,
        EffectType::Doubler,
        EffectType::TapeStop,
        EffectType::Reverse,
        EffectType::BackVerb,
        EffectType::Underwater,
        EffectType::Halftime,
        EffectType::TapeStart,
        EffectType::Harmonies,
        EffectType::Glitch,
        EffectType::Formant,
        EffectType::Shimmer,
        EffectType::Freeze,
        EffectType::Riser,
        EffectType::Spinback,
        EffectType::Granular,
        EffectType::Orbit,
        EffectType::Flanger,
        EffectType::Delay,
        EffectType::Chorus,
        EffectType::Tremolo,
    ];

    pub fn name(self) -> &'static str {
        match self {
            EffectType::Stutter => "Stutter",
            EffectType::Throw => "Throw",
            EffectType::Deep => "Deep",
            EffectType::High => "High",
            EffectType::Chop => "Chop",
            EffectType::Dirt => "Dirt",
            EffectType::Phone => "Phone",
            EffectType::Doubler => "Doubler",
            EffectType::TapeStop => "Tape Stop",
            EffectType::Reverse => "Reverse",
            EffectType::BackVerb => "BackVerb",
            EffectType::Underwater => "Underwater",
            EffectType::Halftime => "Halftime",
            EffectType::TapeStart => "Tape Start",
            EffectType::Harmonies => "Harmonies",
            EffectType::Glitch => "Glitch",
            EffectType::Formant => "Formant",
            EffectType::Shimmer => "Shimmer",
            EffectType::Freeze => "Freeze",
            EffectType::Riser => "Riser",
            EffectType::Spinback => "Spinback",
            EffectType::Granular => "Granular",
            EffectType::Orbit => "Orbit",
            EffectType::Flanger => "Flanger",
            EffectType::Delay => "Delay",
            EffectType::Chorus => "Chorus",
            EffectType::Tremolo => "Tremolo",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            EffectType::Stutter => "Pre-word lead-in vocal stutter & loop repeat",
            EffectType::Throw => "Ping-pong dub delay & stereo tail",
            EffectType::Deep => "Pitch down & dark low-end body",
            EffectType::High => "Pitch up & airy top-end lift",
            EffectType::Chop => "Tempo-synced smoothed trance gate",
            EffectType::Dirt => "2x oversampled tube, tape, fuzz & bitcrush",
            EffectType::Phone => "Bandpass carbon mic & subtle grit",
            EffectType::Doubler => "Haas stereo width & micro-detune",
            EffectType::TapeStop => "Hold-and-brake tape speed curve",
            EffectType::Reverse => "Crossfaded time flip & bloom",
            EffectType::BackVerb => "Reverse reverb swell leading into the word",
            EffectType::Underwater => "Submerged 24dB lowpass, liquid wobble & dark reverb",
            EffectType::Halftime => "BPM-synced 0.5x half-speed slowdown & dark warmth",
            EffectType::TapeStart => "Vinyl spin-up speed curve & filter sweep",
            EffectType::Harmonies => "2–4 voice diatonic key-locked choir & stereo spread",
            EffectType::Glitch => "Raw v1 rhythmic slice repeat, gate & decay",
            EffectType::Formant => "Pitch-locked STFT cepstral vocal timbre shift",
            EffectType::Shimmer => "Octave-pitched feedback reverb & ethereal tail",
            EffectType::Freeze => "Spectral FFT vocal freeze pad & shimmer decay",
            EffectType::Riser => "Vocal reverb riser with pitch climb & filter sweep",
            EffectType::Spinback => "DJ vinyl backspin & BPM-synced platter scratch",
            EffectType::Granular => "Stereo micro-grain vocal cloud & octave sparkle",
            EffectType::Orbit => "BPM-synced 8D spatial auto-pan & depth filter",
            EffectType::Flanger => "BPM-synced stereo jet flanger & resonant sweep",
            EffectType::Delay => "BPM-synced stereo echo with vocal ducking & tape warmth",
            EffectType::Chorus => "Lush 3-voice analog stereo ensemble chorus",
            EffectType::Tremolo => "BPM-synced rhythmic amplitude & stereo-phase modulation",
        }
    }

    pub fn color(self) -> &'static str {
        match self {
            EffectType::Stutter => "#D17A4A",
            EffectType::Throw => "#5496A8",
            EffectType::Deep => "#8274B5",
            EffectType::High => "#B57298",
            EffectType::Chop => "#C4A24E",
            EffectType::Dirt => "#C25B56",
            EffectType::Phone => "#6A9E78",
            EffectType::Doubler => "#5B84B5",
            EffectType::TapeStop => "#CC8246",
            EffectType::Reverse => "#55A196",
            EffectType::BackVerb => "#9A7BC2",
            EffectType::Underwater => "#4A86A8",
            EffectType::Halftime => "#6E78B8",
            EffectType::TapeStart => "#C99549",
            EffectType::Harmonies => "#B86B8E",
            EffectType::Glitch => "#B8935A",
            EffectType::Formant => "#A66E9E",
            EffectType::Shimmer => "#6FA3B8",
            EffectType::Freeze => "#6B93A8",
            EffectType::Riser => "#D48852",
            EffectType::Spinback => "#C46B5E",
            EffectType::Granular => "#7A9E8A",
            EffectType::Orbit => "#5D8F9E",
            EffectType::Flanger => "#8B7BB8",
            EffectType::Delay => "#4D9E9E",
            EffectType::Chorus => "#5B9E88",
            EffectType::Tremolo => "#C48A4E",
        }
    }

    pub fn default_params(self) -> EffectParams {
        let mut p = EffectParams::default();
        match self {
            EffectType::Stutter => {
                p.mix = 0.92;
                p.rate = SyncRate::Eighth;
                p.repeats = 2;
                p.fade_in = 0.45;
                p.pan = 0.0;
                p.stutter_lead_in = true;
                p.duty = 0.78;
                p.depth = 0.20;
                p.reverb = 0.28;
                p.tone = 0.92;
            }
            EffectType::Throw => {
                p.mix = 0.55;
                p.rate = SyncRate::Quarter;
                p.feedback = 0.52;
                p.tone = 0.45;
                p.width = 0.75;
                p.reverb = 0.30;
            }
            EffectType::Deep => {
                p.mix = 1.0;
                p.pitch_semitones = -5.0;
                p.tone = 0.40;
                p.reverb = 0.15;
            }
            EffectType::High => {
                p.mix = 1.0;
                p.pitch_semitones = 12.0;
                p.tone = 0.72;
                p.reverb = 0.18;
            }
            EffectType::Chop => {
                p.mix = 1.0;
                p.rate = SyncRate::Sixteenth;
                p.duty = 0.50;
                p.depth = 0.95;
            }
            EffectType::Dirt => {
                p.mix = 0.85;
                p.dirt_type = DirtType::Tube;
                p.drive = 0.55;
                p.tone = 0.65;
            }
            EffectType::Phone => {
                p.mix = 1.0;
                p.tone = 0.50;
                p.drive = 0.35;
                p.depth = 0.18;
            }
            EffectType::Doubler => {
                p.mix = 0.70;
                p.width = 0.75;
                p.depth = 0.38;
                p.tone = 0.75;
            }
            EffectType::TapeStop => {
                p.mix = 1.0;
                p.start_hold = 0.18;
                p.bend = 0.25;
                p.tone = 0.65;
            }
            EffectType::Reverse => {
                p.mix = 1.0;
                p.tone = 0.75;
                p.reverb = 0.28;
            }
            EffectType::BackVerb => {
                p.mix = 0.85;
                p.reverb = 0.55;
                p.tone = 0.70;
                p.width = 0.80;
            }
            EffectType::Underwater => {
                p.mix = 1.0;
                p.tone = 0.35;
                p.depth = 0.35;
                p.reverb = 0.35;
            }
            EffectType::Halftime => {
                p.mix = 1.0;
                p.rate = SyncRate::Half;
                p.duty = 0.35;
                p.tone = 0.62;
                p.reverb = 0.12;
            }
            EffectType::TapeStart => {
                p.mix = 1.0;
                p.start_hold = 0.22;
                p.bend = 0.25;
                p.tone = 0.65;
            }
            EffectType::Harmonies => {
                p.mix = 0.68;
                p.harmony_scale = HarmonyScale::Minor;
                p.harmony_key = MusicalKey::Off;
                p.voices = 3;
                p.width = 0.85;
                p.reverb = 0.25;
                p.tone = 0.72;
            }
            EffectType::Glitch => {
                p.mix = 1.0;
                p.rate = SyncRate::Sixteenth;
                p.duty = 0.85;
                p.depth = 0.25;
                p.tone = 0.85;
            }
            EffectType::Formant => {
                p.mix = 1.0;
                p.formant_semitones = -3.5;
                p.tone = 0.62;
                p.reverb = 0.10;
            }
            EffectType::Shimmer => {
                p.mix = 0.68;
                p.pitch_semitones = 12.0;
                p.reverb = 0.78;
                p.feedback = 0.55;
                p.tone = 0.72;
                p.width = 0.85;
            }
            EffectType::Freeze => {
                p.mix = 0.88;
                p.reverb = 0.62;
                p.tone = 0.66;
                p.depth = 0.35;
                p.width = 0.85;
            }
            EffectType::Riser => {
                p.mix = 0.90;
                p.riser_lead_in = true;
                p.reverb = 0.68;
                p.pitch_semitones = 7.0;
                p.tone = 0.78;
                p.width = 0.88;
            }
            EffectType::Spinback => {
                p.mix = 1.0;
                p.spinback_scratch = false;
                p.rate = SyncRate::Eighth;
                p.drive = 0.65;
                p.duty = 0.72;
                p.tone = 0.68;
            }
            EffectType::Granular => {
                p.mix = 0.75;
                p.duty = 0.45;
                p.depth = 0.65;
                p.pitch_semitones = 12.0;
                p.width = 0.88;
                p.reverb = 0.38;
                p.tone = 0.74;
            }
            EffectType::Orbit => {
                p.mix = 1.0;
                p.rate = SyncRate::Half;
                p.depth = 0.85;
                p.width = 0.65;
                p.reverb = 0.22;
                p.tone = 0.72;
            }
            EffectType::Flanger => {
                p.mix = 0.72;
                p.rate = SyncRate::Half;
                p.depth = 0.65;
                p.feedback = 0.58;
                p.width = 0.80;
                p.tone = 0.70;
            }
            EffectType::Delay => {
                p.mix = 0.50;
                p.rate = SyncRate::Eighth;
                p.feedback = 0.45;
                p.tone = 0.58;
                p.width = 0.60;
                p.depth = 0.35;
            }
            EffectType::Chorus => {
                p.mix = 0.62;
                p.rate = SyncRate::Half;
                p.depth = 0.55;
                p.width = 0.85;
                p.tone = 0.72;
            }
            EffectType::Tremolo => {
                p.mix = 1.0;
                p.rate = SyncRate::Eighth;
                p.depth = 0.75;
                p.duty = 0.55;
                p.width = 0.35;
                p.tone = 0.80;
            }
        }
        p.clamped(self)
    }

    pub fn meta(self) -> EffectMeta {
        EffectMeta {
            kind: self,
            name: self.name(),
            tagline: self.tagline(),
            color: self.color(),
            default_params: self.default_params(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectMeta {
    pub kind: EffectType,
    pub name: &'static str,
    pub tagline: &'static str,
    pub color: &'static str,
    pub default_params: EffectParams,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SyncRate {
    #[serde(rename = "1/1")]
    Whole,
    #[serde(rename = "1/2")]
    Half,
    #[serde(rename = "1/4")]
    Quarter,
    #[serde(rename = "1/8D")]
    EighthDot,
    #[serde(rename = "1/8")]
    Eighth,
    #[serde(rename = "1/8T")]
    EighthTrip,
    #[serde(rename = "1/16")]
    Sixteenth,
    #[serde(rename = "1/16T")]
    SixteenthTrip,
    #[serde(rename = "1/32")]
    ThirtySecond,
}

impl Default for SyncRate {
    fn default() -> Self {
        SyncRate::Sixteenth
    }
}

impl SyncRate {
    pub const ALL: [SyncRate; 9] = [
        SyncRate::Whole,
        SyncRate::Half,
        SyncRate::Quarter,
        SyncRate::EighthDot,
        SyncRate::Eighth,
        SyncRate::EighthTrip,
        SyncRate::Sixteenth,
        SyncRate::SixteenthTrip,
        SyncRate::ThirtySecond,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SyncRate::Whole => "1/1",
            SyncRate::Half => "1/2",
            SyncRate::Quarter => "1/4",
            SyncRate::EighthDot => "1/8D",
            SyncRate::Eighth => "1/8",
            SyncRate::EighthTrip => "1/8T",
            SyncRate::Sixteenth => "1/16",
            SyncRate::SixteenthTrip => "1/16T",
            SyncRate::ThirtySecond => "1/32",
        }
    }

    pub fn beats(self) -> f64 {
        match self {
            SyncRate::Whole => 4.0,
            SyncRate::Half => 2.0,
            SyncRate::Quarter => 1.0,
            SyncRate::EighthDot => 0.75,
            SyncRate::Eighth => 0.5,
            SyncRate::EighthTrip => 1.0 / 3.0,
            SyncRate::Sixteenth => 0.25,
            SyncRate::SixteenthTrip => 1.0 / 6.0,
            SyncRate::ThirtySecond => 0.125,
        }
    }

    pub fn duration_secs(self, bpm: f64) -> f64 {
        let safe_bpm = bpm.clamp(40.0, 240.0);
        (60.0 / safe_bpm) * self.beats()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DirtType {
    Tube,
    Tape,
    Crush,
    Fuzz,
}

impl Default for DirtType {
    fn default() -> Self {
        DirtType::Tube
    }
}

impl DirtType {
    pub const ALL: [DirtType; 4] = [
        DirtType::Tube,
        DirtType::Tape,
        DirtType::Crush,
        DirtType::Fuzz,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DirtType::Tube => "Tube",
            DirtType::Tape => "Tape",
            DirtType::Crush => "Crush",
            DirtType::Fuzz => "Fuzz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HarmonyScale {
    Major,
    Minor,
    Power,
    Octave,
    Choir,
}

impl Default for HarmonyScale {
    fn default() -> Self {
        HarmonyScale::Minor
    }
}

impl HarmonyScale {
    pub const ALL: [HarmonyScale; 5] = [
        HarmonyScale::Major,
        HarmonyScale::Minor,
        HarmonyScale::Power,
        HarmonyScale::Octave,
        HarmonyScale::Choir,
    ];

    pub fn label(self) -> &'static str {
        match self {
            HarmonyScale::Major => "Major",
            HarmonyScale::Minor => "Minor",
            HarmonyScale::Power => "Fifths",
            HarmonyScale::Octave => "Octaves",
            HarmonyScale::Choir => "Choir",
        }
    }

    pub fn intervals(self) -> [f32; 4] {
        match self {
            HarmonyScale::Major => [4.0, 7.0, 12.0, -12.0],
            HarmonyScale::Minor => [3.0, 7.0, 12.0, -12.0],
            HarmonyScale::Power => [7.0, -5.0, 12.0, -12.0],
            HarmonyScale::Octave => [12.0, -12.0, 12.09, -11.91],
            HarmonyScale::Choir => [4.0, 7.0, -5.0, 12.0],
        }
    }

    pub fn diatonic_degrees(self) -> Option<[i32; 7]> {
        match self {
            HarmonyScale::Major | HarmonyScale::Choir => Some([0, 2, 4, 5, 7, 9, 11]),
            HarmonyScale::Minor => Some([0, 2, 3, 5, 7, 8, 10]),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MusicalKey {
    Off,
    C,
    Cs,
    D,
    Eb,
    E,
    F,
    Fs,
    G,
    Ab,
    A,
    Bb,
    B,
}

impl Default for MusicalKey {
    fn default() -> Self {
        MusicalKey::Off
    }
}

impl MusicalKey {
    pub const ALL: [MusicalKey; 13] = [
        MusicalKey::Off,
        MusicalKey::C,
        MusicalKey::Cs,
        MusicalKey::D,
        MusicalKey::Eb,
        MusicalKey::E,
        MusicalKey::F,
        MusicalKey::Fs,
        MusicalKey::G,
        MusicalKey::Ab,
        MusicalKey::A,
        MusicalKey::Bb,
        MusicalKey::B,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MusicalKey::Off => "Free",
            MusicalKey::C => "C",
            MusicalKey::Cs => "C#",
            MusicalKey::D => "D",
            MusicalKey::Eb => "Eb",
            MusicalKey::E => "E",
            MusicalKey::F => "F",
            MusicalKey::Fs => "F#",
            MusicalKey::G => "G",
            MusicalKey::Ab => "Ab",
            MusicalKey::A => "A",
            MusicalKey::Bb => "Bb",
            MusicalKey::B => "B",
        }
    }

    pub fn root_pc(self) -> Option<i32> {
        match self {
            MusicalKey::Off => None,
            MusicalKey::C => Some(0),
            MusicalKey::Cs => Some(1),
            MusicalKey::D => Some(2),
            MusicalKey::Eb => Some(3),
            MusicalKey::E => Some(4),
            MusicalKey::F => Some(5),
            MusicalKey::Fs => Some(6),
            MusicalKey::G => Some(7),
            MusicalKey::Ab => Some(8),
            MusicalKey::A => Some(9),
            MusicalKey::Bb => Some(10),
            MusicalKey::B => Some(11),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectParams {
    pub mix: f32,
    pub rate: SyncRate,
    pub repeats: u8,
    pub fade_in: f32,
    pub pan: f32,
    pub stutter_lead_in: bool,
    pub riser_lead_in: bool,
    pub spinback_scratch: bool,
    pub feedback: f32,
    pub tone: f32,
    pub pitch_semitones: f32,
    pub formant_semitones: f32,
    pub drive: f32,
    pub dirt_type: DirtType,
    pub depth: f32,
    pub width: f32,
    pub reverb: f32,
    pub start_hold: f32,
    pub bend: f32,
    pub duty: f32,
    pub harmony_scale: HarmonyScale,
    pub harmony_key: MusicalKey,
    pub voices: u8,
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            mix: 1.0,
            rate: SyncRate::Eighth,
            repeats: 2,
            fade_in: 0.45,
            pan: 0.0,
            stutter_lead_in: true,
            riser_lead_in: true,
            spinback_scratch: false,
            feedback: 0.45,
            tone: 0.65,
            pitch_semitones: 0.0,
            formant_semitones: 0.0,
            drive: 0.45,
            dirt_type: DirtType::Tube,
            depth: 0.5,
            width: 0.65,
            reverb: 0.2,
            start_hold: 0.15,
            bend: 0.2,
            duty: 0.65,
            harmony_scale: HarmonyScale::Minor,
            harmony_key: MusicalKey::Off,
            voices: 3,
        }
    }
}

impl EffectParams {
    pub fn clamped(mut self, effect: EffectType) -> Self {
        self.mix = clean_f32(self.mix, 1.0).clamp(0.0, 1.0);
        self.repeats = self.repeats.clamp(1, 8);
        self.fade_in = clean_f32(self.fade_in, 0.45).clamp(0.0, 1.0);
        self.pan = clean_f32(self.pan, 0.0).clamp(-1.0, 1.0);
        self.feedback = clean_f32(self.feedback, 0.45).clamp(0.0, 0.92);
        self.tone = clean_f32(self.tone, 0.65).clamp(0.0, 1.0);
        self.formant_semitones = clean_f32(self.formant_semitones, 0.0).clamp(-12.0, 12.0);
        self.drive = clean_f32(self.drive, 0.45).clamp(0.0, 1.0);
        self.depth = clean_f32(self.depth, 0.5).clamp(0.0, 1.0);
        self.width = clean_f32(self.width, 0.65).clamp(0.0, 1.0);
        self.reverb = clean_f32(self.reverb, 0.2).clamp(0.0, 1.0);
        self.start_hold = clean_f32(self.start_hold, 0.15).clamp(0.0, 0.85);
        self.bend = clean_f32(self.bend, 0.2).clamp(-1.0, 1.0);
        self.duty = clean_f32(self.duty, 0.65).clamp(0.10, 0.95);
        self.voices = self.voices.clamp(2, 4);

        self.pitch_semitones = match effect {
            EffectType::Deep => clean_f32(self.pitch_semitones, -5.0).clamp(-12.0, -1.0),
            EffectType::High => clean_f32(self.pitch_semitones, 12.0).clamp(1.0, 12.0),
            EffectType::Riser => clean_f32(self.pitch_semitones, 7.0).clamp(0.0, 12.0),
            EffectType::Shimmer => clean_f32(self.pitch_semitones, 12.0).clamp(-12.0, 12.0),
            EffectType::Granular => clean_f32(self.pitch_semitones, 12.0).clamp(-12.0, 12.0),
            _ => clean_f32(self.pitch_semitones, 0.0).clamp(-12.0, 12.0),
        };
        self
    }
}

fn clean_f32(v: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        fallback
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectRegion {
    pub id: u64,
    pub effect: EffectType,
    pub start_sec: f64,
    pub end_sec: f64,
    pub lane: usize,
    pub params: EffectParams,
    pub bypassed: bool,
    pub gain_db: f32,
    pub fade_in_frac: f32,
    pub fade_out_frac: f32,
}

impl Default for EffectRegion {
    fn default() -> Self {
        Self {
            id: 1,
            effect: EffectType::Stutter,
            start_sec: 0.0,
            end_sec: 0.5,
            lane: 0,
            params: EffectType::Stutter.default_params(),
            bypassed: false,
            gain_db: 0.0,
            fade_in_frac: 0.0,
            fade_out_frac: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaybackMode {
    Solo,
    WithSong,
}

impl Default for PlaybackMode {
    fn default() -> Self {
        PlaybackMode::Solo
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Snapshot {
    pub regions: Vec<EffectRegion>,
    pub bpm: f64,
    pub snap: bool,
    pub next_region_id: u64,
    pub muted_lanes: Vec<usize>,
    pub solo_lanes: Vec<usize>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            bpm: 120.0,
            snap: true,
            next_region_id: 1,
            muted_lanes: Vec::new(),
            solo_lanes: Vec::new(),
        }
    }
}

pub const MIN_FREE_LANES: usize = 6;
pub const MAX_FREE_LANES: usize = 16;

/// Returns the visible lane count without overwriting any region's manually placed `lane`.
/// Keeps at least `MIN_FREE_LANES` rows and always leaves 1 open lane below the lowest used lane
/// (up to `MAX_FREE_LANES`) so users can place and stack effects freely anywhere on the timeline.
pub fn compute_lane_count(regions: &[EffectRegion]) -> usize {
    let max_used = regions.iter().map(|r| r.lane + 1).max().unwrap_or(0);
    let desired = if max_used >= MIN_FREE_LANES {
        max_used + 1
    } else {
        MIN_FREE_LANES
    };
    desired.clamp(MIN_FREE_LANES, MAX_FREE_LANES)
}

#[allow(dead_code)]
pub fn pack_lanes(regions: &mut [EffectRegion]) -> usize {
    if regions.is_empty() {
        return 1;
    }

    let mut order: Vec<usize> = (0..regions.len()).collect();
    order.sort_by(|&a, &b| {
        regions[a]
            .start_sec
            .total_cmp(&regions[b].start_sec)
            .then_with(|| regions[a].end_sec.total_cmp(&regions[b].end_sec))
            .then_with(|| regions[a].id.cmp(&regions[b].id))
    });

    let mut lane_ends: Vec<f64> = Vec::new();
    const EPSILON: f64 = 1e-4;

    for idx in order {
        let start = regions[idx].start_sec;
        let end = regions[idx].end_sec;
        let mut chosen = None;

        for (lane_idx, lane_end) in lane_ends.iter().enumerate() {
            if *lane_end <= start + EPSILON {
                chosen = Some(lane_idx);
                break;
            }
        }

        let lane = match chosen {
            Some(l) => {
                lane_ends[l] = end;
                l
            }
            None => {
                let l = lane_ends.len();
                lane_ends.push(end);
                l
            }
        };

        regions[idx].lane = lane;
    }

    lane_ends.len().max(1)
}

pub fn default_brush_map() -> HashMap<EffectType, EffectParams> {
    let mut map = HashMap::with_capacity(EffectType::ALL.len());
    for eff in EffectType::ALL {
        map.insert(eff, eff.default_params());
    }
    map
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectPreset {
    pub name: String,
    pub effect: EffectType,
    pub params: EffectParams,
    #[serde(default)]
    pub factory: bool,
}

pub fn factory_presets() -> Vec<EffectPreset> {
    let mut out = Vec::new();

    let mut p = EffectType::Stutter.default_params();
    p.stutter_lead_in = true; p.repeats = 2; p.rate = SyncRate::Eighth; p.fade_in = 0.45; p.reverb = 0.25;
    out.push(EffectPreset { name: "UK Drill Lead-In".into(), effect: EffectType::Stutter, params: p, factory: true });

    let mut p = EffectType::Stutter.default_params();
    p.stutter_lead_in = true; p.repeats = 4; p.rate = SyncRate::Sixteenth; p.fade_in = 0.72; p.reverb = 0.52;
    out.push(EffectPreset { name: "Fast Swell 4x".into(), effect: EffectType::Stutter, params: p, factory: true });

    let mut p = EffectType::Stutter.default_params();
    p.stutter_lead_in = false; p.rate = SyncRate::Sixteenth; p.duty = 0.65; p.reverb = 0.35;
    out.push(EffectPreset { name: "Loop Verb 1/16".into(), effect: EffectType::Stutter, params: p, factory: true });

    let mut p = EffectType::Glitch.default_params();
    p.rate = SyncRate::Sixteenth; p.duty = 0.85; p.depth = 0.25; p.tone = 0.85;
    out.push(EffectPreset { name: "Classic v1 1/16".into(), effect: EffectType::Glitch, params: p, factory: true });

    let mut p = EffectType::Glitch.default_params();
    p.rate = SyncRate::ThirtySecond; p.duty = 0.70; p.depth = 0.50; p.tone = 0.60;
    out.push(EffectPreset { name: "Ratchet 1/32".into(), effect: EffectType::Glitch, params: p, factory: true });

    let mut p = EffectType::BackVerb.default_params();
    p.reverb = 0.45; p.tone = 0.75; p.width = 0.85;
    out.push(EffectPreset { name: "Tight Swell".into(), effect: EffectType::BackVerb, params: p, factory: true });

    let mut p = EffectType::BackVerb.default_params();
    p.reverb = 0.88; p.tone = 0.45; p.width = 1.0; p.mix = 0.95;
    out.push(EffectPreset { name: "Cinema Ghost".into(), effect: EffectType::BackVerb, params: p, factory: true });

    let mut p = EffectType::Underwater.default_params();
    p.tone = 0.22; p.depth = 0.45; p.reverb = 0.50;
    out.push(EffectPreset { name: "Deep Abyss".into(), effect: EffectType::Underwater, params: p, factory: true });

    let mut p = EffectType::Underwater.default_params();
    p.tone = 0.55; p.depth = 0.20; p.reverb = 0.20;
    out.push(EffectPreset { name: "Club Outside".into(), effect: EffectType::Underwater, params: p, factory: true });

    let mut p = EffectType::Halftime.default_params();
    p.rate = SyncRate::Half; p.tone = 0.55; p.reverb = 0.15;
    out.push(EffectPreset { name: "Trap 1/2 Bar".into(), effect: EffectType::Halftime, params: p, factory: true });

    let mut p = EffectType::Halftime.default_params();
    p.rate = SyncRate::Whole; p.tone = 0.38; p.reverb = 0.32;
    out.push(EffectPreset { name: "Dark 1 Bar".into(), effect: EffectType::Halftime, params: p, factory: true });

    let mut p = EffectType::TapeStart.default_params();
    p.start_hold = 0.15; p.bend = 0.40;
    out.push(EffectPreset { name: "Vinyl Launch".into(), effect: EffectType::TapeStart, params: p, factory: true });

    let mut p = EffectType::TapeStop.default_params();
    p.start_hold = 0.12; p.bend = 0.45;
    out.push(EffectPreset { name: "Hard Brake".into(), effect: EffectType::TapeStop, params: p, factory: true });

    let mut p = EffectType::Harmonies.default_params();
    p.harmony_scale = HarmonyScale::Minor; p.harmony_key = MusicalKey::Off; p.voices = 3; p.width = 0.90; p.reverb = 0.30;
    out.push(EffectPreset { name: "Dark Minor Trio".into(), effect: EffectType::Harmonies, params: p, factory: true });

    let mut p = EffectType::Harmonies.default_params();
    p.harmony_scale = HarmonyScale::Choir; p.harmony_key = MusicalKey::C; p.voices = 4; p.width = 1.0; p.reverb = 0.48; p.mix = 0.78;
    out.push(EffectPreset { name: "Wide 4-Voice Choir".into(), effect: EffectType::Harmonies, params: p, factory: true });

    let mut p = EffectType::Formant.default_params();
    p.formant_semitones = -4.5; p.tone = 0.55; p.reverb = 0.12;
    out.push(EffectPreset { name: "Deep Throat".into(), effect: EffectType::Formant, params: p, factory: true });

    let mut p = EffectType::Formant.default_params();
    p.formant_semitones = 4.5; p.tone = 0.78; p.reverb = 0.15;
    out.push(EffectPreset { name: "Bright Air".into(), effect: EffectType::Formant, params: p, factory: true });

    let mut p = EffectType::Shimmer.default_params();
    p.pitch_semitones = 12.0; p.reverb = 0.85; p.feedback = 0.65; p.tone = 0.78; p.mix = 0.72;
    out.push(EffectPreset { name: "Angel Cloud".into(), effect: EffectType::Shimmer, params: p, factory: true });

    let mut p = EffectType::Shimmer.default_params();
    p.pitch_semitones = -12.0; p.reverb = 0.80; p.feedback = 0.52; p.tone = 0.40; p.mix = 0.65;
    out.push(EffectPreset { name: "Sub Cathedral".into(), effect: EffectType::Shimmer, params: p, factory: true });

    let mut p = EffectType::Freeze.default_params();
    p.reverb = 0.75; p.tone = 0.68; p.depth = 0.40; p.width = 0.90; p.mix = 0.90;
    out.push(EffectPreset { name: "Infinite Pad".into(), effect: EffectType::Freeze, params: p, factory: true });

    let mut p = EffectType::Freeze.default_params();
    p.reverb = 0.40; p.tone = 0.42; p.depth = 0.20; p.width = 0.75; p.mix = 0.85;
    out.push(EffectPreset { name: "Dark Drone".into(), effect: EffectType::Freeze, params: p, factory: true });

    let mut p = EffectType::Riser.default_params();
    p.riser_lead_in = true; p.reverb = 0.75; p.pitch_semitones = 12.0; p.tone = 0.85; p.width = 0.95; p.mix = 0.95;
    out.push(EffectPreset { name: "Drop Lift +12st".into(), effect: EffectType::Riser, params: p, factory: true });

    let mut p = EffectType::Riser.default_params();
    p.riser_lead_in = true; p.reverb = 0.55; p.pitch_semitones = 5.0; p.tone = 0.72; p.width = 0.82; p.mix = 0.88;
    out.push(EffectPreset { name: "Tight Vocal Pull".into(), effect: EffectType::Riser, params: p, factory: true });

    let mut p = EffectType::Riser.default_params();
    p.riser_lead_in = false; p.reverb = 0.70; p.pitch_semitones = 7.0; p.tone = 0.80; p.width = 0.90; p.mix = 0.92;
    out.push(EffectPreset { name: "In-Region Sweep".into(), effect: EffectType::Riser, params: p, factory: true });

    let mut p = EffectType::Spinback.default_params();
    p.spinback_scratch = false; p.drive = 0.72; p.tone = 0.70;
    out.push(EffectPreset { name: "DJ Backspin".into(), effect: EffectType::Spinback, params: p, factory: true });

    let mut p = EffectType::Spinback.default_params();
    p.spinback_scratch = true; p.rate = SyncRate::Eighth; p.drive = 0.60; p.duty = 0.70; p.tone = 0.75;
    out.push(EffectPreset { name: "Chirp Scratch 1/8".into(), effect: EffectType::Spinback, params: p, factory: true });

    let mut p = EffectType::Granular.default_params();
    p.duty = 0.42; p.depth = 0.70; p.pitch_semitones = 12.0; p.width = 0.92; p.reverb = 0.45; p.mix = 0.78;
    out.push(EffectPreset { name: "Crystal Dust".into(), effect: EffectType::Granular, params: p, factory: true });

    let mut p = EffectType::Granular.default_params();
    p.duty = 0.70; p.depth = 0.55; p.pitch_semitones = -12.0; p.width = 0.80; p.reverb = 0.50; p.mix = 0.72;
    out.push(EffectPreset { name: "Dark Swarm".into(), effect: EffectType::Granular, params: p, factory: true });

    let mut p = EffectType::Orbit.default_params();
    p.rate = SyncRate::Half; p.depth = 0.90; p.width = 0.72; p.reverb = 0.28; p.tone = 0.75;
    out.push(EffectPreset { name: "8D Circle 1/2".into(), effect: EffectType::Orbit, params: p, factory: true });

    let mut p = EffectType::Orbit.default_params();
    p.rate = SyncRate::Sixteenth; p.depth = 0.82; p.width = 0.35; p.reverb = 0.12; p.tone = 0.85;
    out.push(EffectPreset { name: "Ping Whip 1/16".into(), effect: EffectType::Orbit, params: p, factory: true });

    let mut p = EffectType::Flanger.default_params();
    p.rate = SyncRate::Half; p.depth = 0.75; p.feedback = 0.68; p.width = 0.85; p.tone = 0.72; p.mix = 0.78;
    out.push(EffectPreset { name: "Jet Sweep".into(), effect: EffectType::Flanger, params: p, factory: true });

    let mut p = EffectType::Flanger.default_params();
    p.rate = SyncRate::Quarter; p.depth = 0.50; p.feedback = 0.42; p.width = 0.92; p.tone = 0.80; p.mix = 0.58;
    out.push(EffectPreset { name: "Liquid Ad-Lib".into(), effect: EffectType::Flanger, params: p, factory: true });

    let mut p = EffectType::Delay.default_params();
    p.rate = SyncRate::Eighth; p.feedback = 0.45; p.tone = 0.60; p.width = 0.55; p.depth = 0.45; p.mix = 0.52;
    out.push(EffectPreset { name: "Vocal 1/8 Duck".into(), effect: EffectType::Delay, params: p, factory: true });

    let mut p = EffectType::Delay.default_params();
    p.rate = SyncRate::Sixteenth; p.feedback = 0.18; p.tone = 0.65; p.width = 0.35; p.depth = 0.15; p.mix = 0.48;
    out.push(EffectPreset { name: "Slapback 1/16".into(), effect: EffectType::Delay, params: p, factory: true });

    let mut p = EffectType::Delay.default_params();
    p.rate = SyncRate::Quarter; p.feedback = 0.68; p.tone = 0.42; p.width = 0.85; p.depth = 0.30; p.mix = 0.58;
    out.push(EffectPreset { name: "Dub Quarter 1/4".into(), effect: EffectType::Delay, params: p, factory: true });

    let mut p = EffectType::Chorus.default_params();
    p.rate = SyncRate::Half; p.depth = 0.52; p.width = 0.88; p.tone = 0.74; p.mix = 0.60;
    out.push(EffectPreset { name: "Lush Vocal Hook".into(), effect: EffectType::Chorus, params: p, factory: true });

    let mut p = EffectType::Chorus.default_params();
    p.rate = SyncRate::Whole; p.depth = 0.82; p.width = 1.0; p.tone = 0.58; p.mix = 0.78;
    out.push(EffectPreset { name: "Wide 80s Ensemble".into(), effect: EffectType::Chorus, params: p, factory: true });

    let mut p = EffectType::Tremolo.default_params();
    p.rate = SyncRate::Eighth; p.depth = 0.78; p.duty = 0.55; p.width = 0.25; p.mix = 1.0;
    out.push(EffectPreset { name: "Pulse 1/8".into(), effect: EffectType::Tremolo, params: p, factory: true });

    let mut p = EffectType::Tremolo.default_params();
    p.rate = SyncRate::Sixteenth; p.depth = 0.88; p.duty = 0.35; p.width = 1.0; p.mix = 1.0;
    out.push(EffectPreset { name: "Stereo Pan 1/16".into(), effect: EffectType::Tremolo, params: p, factory: true });

    out
}

#[derive(Debug, Clone, Serialize)]
pub struct MetaResponse {
    pub version: &'static str,
    pub effects: Vec<EffectMeta>,
    pub sync_rates: Vec<&'static str>,
    pub dirt_types: Vec<&'static str>,
    pub harmony_scales: Vec<&'static str>,
    pub musical_keys: Vec<&'static str>,
}

impl MetaResponse {
    pub fn build() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            effects: EffectType::ALL.iter().map(|e| e.meta()).collect(),
            sync_rates: SyncRate::ALL.iter().map(|r| r.label()).collect(),
            dirt_types: DirtType::ALL.iter().map(|d| d.label()).collect(),
            harmony_scales: HarmonyScale::ALL.iter().map(|h| h.label()).collect(),
            musical_keys: MusicalKey::ALL.iter().map(|k| k.label()).collect(),
        }
    }
}
