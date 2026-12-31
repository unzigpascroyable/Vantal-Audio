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
}

impl EffectType {
    pub const ALL: [EffectType; 16] = [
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
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            EffectType::Stutter => "Lead-in S-s-so vocal stutter & loop repeat",
            EffectType::Throw => "Ping-pong dub delay & stereo tail",
            EffectType::Deep => "Pitch down & dark low-end body",
            EffectType::High => "Pitch up & airy top-end lift",
            EffectType::Chop => "Tempo-synced smoothed trance gate",
            EffectType::Dirt => "4-mode tube, tape, crush & fuzz",
            EffectType::Phone => "Bandpass carbon mic & subtle grit",
            EffectType::Doubler => "Haas stereo width & micro-detune",
            EffectType::TapeStop => "Hold-and-brake tape speed curve",
            EffectType::Reverse => "Crossfaded time flip & bloom",
            EffectType::BackVerb => "Reverse reverb swell leading into the word",
            EffectType::Underwater => "Submerged 24dB lowpass, liquid wobble & dark reverb",
            EffectType::Halftime => "BPM-synced 0.5x half-speed slowdown & dark warmth",
            EffectType::TapeStart => "Vinyl spin-up speed curve & filter sweep",
            EffectType::Harmonies => "2–4 voice scale-locked choir & stereo spread",
            EffectType::Glitch => "Raw v1 rhythmic slice repeat, gate & decay",
        }
    }

    /// Matte, desaturated studio-instrument pigment colors (zero neon).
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
    pub feedback: f32,
    pub tone: f32,
    pub pitch_semitones: f32,
    pub drive: f32,
    pub dirt_type: DirtType,
    pub depth: f32,
    pub width: f32,
    pub reverb: f32,
    pub start_hold: f32,
    pub bend: f32,
    pub duty: f32,
    pub harmony_scale: HarmonyScale,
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
            feedback: 0.45,
            tone: 0.65,
            pitch_semitones: 0.0,
            drive: 0.45,
            dirt_type: DirtType::Tube,
            depth: 0.5,
            width: 0.65,
            reverb: 0.2,
            start_hold: 0.15,
            bend: 0.2,
            duty: 0.65,
            harmony_scale: HarmonyScale::Minor,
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
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            regions: Vec::new(),
            bpm: 120.0,
            snap: true,
            next_region_id: 1,
        }
    }
}

/// Assigns non-overlapping horizontal lane indices to regions via greedy interval packing.
/// Returns the total lane count (at least 1).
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
    out.push(EffectPreset { name: "UK Drill S-s-so".into(), effect: EffectType::Stutter, params: p, factory: true });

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
    p.harmony_scale = HarmonyScale::Minor; p.voices = 3; p.width = 0.90; p.reverb = 0.30;
    out.push(EffectPreset { name: "Dark Minor Trio".into(), effect: EffectType::Harmonies, params: p, factory: true });

    let mut p = EffectType::Harmonies.default_params();
    p.harmony_scale = HarmonyScale::Choir; p.voices = 4; p.width = 1.0; p.reverb = 0.48; p.mix = 0.78;
    out.push(EffectPreset { name: "Wide 4-Voice Choir".into(), effect: EffectType::Harmonies, params: p, factory: true });

    out
}

#[derive(Debug, Clone, Serialize)]
pub struct MetaResponse {
    pub version: &'static str,
    pub effects: Vec<EffectMeta>,
    pub sync_rates: Vec<&'static str>,
    pub dirt_types: Vec<&'static str>,
    pub harmony_scales: Vec<&'static str>,
}

impl MetaResponse {
    pub fn build() -> Self {
        Self {
            version: env!("CARGO_PKG_VERSION"),
            effects: EffectType::ALL.iter().map(|e| e.meta()).collect(),
            sync_rates: SyncRate::ALL.iter().map(|r| r.label()).collect(),
            dirt_types: DirtType::ALL.iter().map(|d| d.label()).collect(),
            harmony_scales: HarmonyScale::ALL.iter().map(|h| h.label()).collect(),
        }
    }
}
