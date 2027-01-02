use std::collections::{HashMap, VecDeque};
use std::io::Cursor;
use std::sync::{Arc, Mutex as StdMutex};

use base64::engine::general_purpose::STANDARD as BASE64_STD;
use base64::Engine as _;
use hound::{SampleFormat, WavReader, WavSpec, WavWriter};
use nih_plug::prelude::*;
use serde::{Deserialize, Serialize};

use crate::dsp::utils::read_interpolated;
use crate::model::{default_brush_map, factory_presets, EffectParams, EffectPreset, EffectType, PlaybackMode, Snapshot};

pub const MAX_CAPTURE_SECONDS: f64 = 3600.0;
pub const MAX_IMPORT_SECONDS: f64 = 3600.0;
pub const MAX_UNDO_LEVELS: usize = 64;
pub const CAPTURE_CHUNK_CAP: usize = 512;
pub const PEAK_BIN_SIZE: usize = 256;

#[derive(Clone)]
pub struct CaptureChunk {
    pub left: [f32; CAPTURE_CHUNK_CAP],
    pub right: [f32; CAPTURE_CHUNK_CAP],
    pub len: usize,
}

impl CaptureChunk {
    pub fn empty() -> Self {
        Self {
            left: [0.0; CAPTURE_CHUNK_CAP],
            right: [0.0; CAPTURE_CHUNK_CAP],
            len: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioClip {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: f32,
    pub name: String,
    pub capture_origin_samples: i64,
}

impl AudioClip {
    pub fn empty(sample_rate: f32) -> Self {
        Self {
            left: Vec::new(),
            right: Vec::new(),
            sample_rate: sample_rate.max(8000.0),
            name: String::new(),
            capture_origin_samples: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn duration_sec(&self) -> f64 {
        let sr = self.sample_rate.max(8000.0) as f64;
        self.len() as f64 / sr
    }
}

#[derive(Debug, Clone)]
pub struct RenderedAudio {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: f32,
    pub generation: u64,
    pub bin_size: usize,
    pub peaks: Vec<f32>,
    pub peak_tones: Vec<f32>,
    pub dry_source: Arc<AudioClip>,
}

impl RenderedAudio {
    pub fn empty(sample_rate: f32) -> Self {
        let sr = sample_rate.max(8000.0);
        Self {
            left: Vec::new(),
            right: Vec::new(),
            sample_rate: sr,
            generation: 0,
            bin_size: PEAK_BIN_SIZE,
            peaks: Vec::new(),
            peak_tones: Vec::new(),
            dry_source: Arc::new(AudioClip::empty(sr)),
        }
    }

    pub fn len(&self) -> usize {
        self.left.len().min(self.right.len())
    }

    pub fn duration_sec(&self) -> f64 {
        let sr = self.sample_rate.max(8000.0) as f64;
        self.len() as f64 / sr
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistedProject {
    pub snapshot: Snapshot,
    pub mode: PlaybackMode,
    pub audio_name: String,
    pub audio_sample_rate: f32,
    pub capture_origin_samples: i64,
    pub audio_wav_b64: Option<String>,
    pub audio_cache_path: Option<String>,
    #[serde(skip)]
    pub hydrated: bool,
}

impl PersistedProject {
    pub fn default_hydrated() -> Self {
        Self {
            snapshot: Snapshot::default(),
            mode: PlaybackMode::Solo,
            audio_name: String::new(),
            audio_sample_rate: 44100.0,
            capture_origin_samples: 0,
            audio_wav_b64: None,
            audio_cache_path: None,
            hydrated: true,
        }
    }
}

#[derive(Params)]
pub struct VantalParams {
    #[persist = "project_state"]
    pub project_state: StdMutex<PersistedProject>,
}

impl Default for VantalParams {
    fn default() -> Self {
        Self {
            project_state: StdMutex::new(PersistedProject::default_hydrated()),
        }
    }
}

#[derive(Clone)]
pub struct UndoEntry {
    pub snapshot: Snapshot,
    pub source: Arc<AudioClip>,
}

pub struct EngineState {
    pub snapshot: Snapshot,
    pub selected_region_id: Option<u64>,
    pub active_brush: EffectType,
    pub brush_defaults: HashMap<EffectType, EffectParams>,
    pub mode: PlaybackMode,
    pub source: Arc<AudioClip>,
    pub cached_wav_b64: Option<String>,
    pub cached_audio_path: Option<String>,
    pub beat: Arc<AudioClip>,
    pub beat_gain: f32,
    pub beat_muted: bool,
    pub presets: Vec<EffectPreset>,
    pub undo_stack: VecDeque<UndoEntry>,
    pub redo_stack: VecDeque<UndoEntry>,
    pub lane_count: usize,
    pub bpm_manual_override: bool,
    pub audio_clipboard: Option<AudioClip>,
    pub last_export_path: Option<String>,
    pub status_message: String,
}

impl EngineState {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            snapshot: Snapshot::default(),
            selected_region_id: None,
            active_brush: EffectType::Stutter,
            brush_defaults: default_brush_map(),
            mode: PlaybackMode::Solo,
            source: Arc::new(AudioClip::empty(sample_rate)),
            cached_wav_b64: None,
            cached_audio_path: None,
            beat: Arc::new(AudioClip::empty(sample_rate)),
            beat_gain: 0.70,
            beat_muted: false,
            presets: load_all_presets(),
            undo_stack: VecDeque::with_capacity(MAX_UNDO_LEVELS),
            redo_stack: VecDeque::with_capacity(MAX_UNDO_LEVELS),
            lane_count: crate::model::MIN_FREE_LANES,
            bpm_manual_override: false,
            audio_clipboard: None,
            last_export_path: None,
            status_message: "Ready — drop a .wav file or press Capture".to_string(),
        }
    }

    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_LEVELS {
            self.undo_stack.pop_front();
        }
        self.undo_stack.push_back(UndoEntry {
            snapshot: self.snapshot.clone(),
            source: self.source.clone(),
        });
        self.redo_stack.clear();
    }

    pub fn sync_to_params(&self, params: &VantalParams, audio_changed: bool) {
        if let Ok(mut guard) = params.project_state.lock() {
            guard.snapshot = self.snapshot.clone();
            guard.mode = self.mode;
            guard.audio_name = self.source.name.clone();
            guard.audio_sample_rate = self.source.sample_rate;
            guard.capture_origin_samples = self.source.capture_origin_samples;
            if audio_changed {
                guard.audio_wav_b64 = self.cached_wav_b64.clone();
                guard.audio_cache_path = self.cached_audio_path.clone();
            }
            guard.hydrated = true;
        }
    }
}

pub fn decode_wav_bytes(
    bytes: &[u8],
    name: String,
    target_sample_rate: f32,
) -> Result<AudioClip, String> {
    let mut reader = WavReader::new(Cursor::new(bytes))
        .map_err(|e| format!("Invalid WAV file: {e}"))?;
    let spec = reader.spec();
    let channels = spec.channels as usize;
    if channels == 0 {
        return Err("WAV file has 0 channels".to_string());
    }

    let src_sr = (spec.sample_rate as f32).max(8000.0);
    let max_frames = (MAX_IMPORT_SECONDS * src_sr as f64) as usize;

    let mut left = Vec::new();
    let mut right = Vec::new();

    match spec.sample_format {
        SampleFormat::Float => {
            let mut ch_idx = 0usize;
            let mut cur_l = 0.0_f32;
            let mut cur_r = 0.0_f32;
            for sample_res in reader.samples::<f32>() {
                let s = sample_res.map_err(|e| format!("WAV decode error: {e}"))?;
                let s = if s.is_finite() { s.clamp(-4.0, 4.0) } else { 0.0 };
                if ch_idx == 0 {
                    cur_l = s;
                    if channels == 1 {
                        cur_r = s;
                    }
                } else if ch_idx == 1 {
                    cur_r = s;
                }
                ch_idx += 1;
                if ch_idx == channels {
                    left.push(cur_l);
                    right.push(cur_r);
                    ch_idx = 0;
                    if left.len() >= max_frames {
                        break;
                    }
                }
            }
        }
        SampleFormat::Int => {
            let bits = spec.bits_per_sample.clamp(8, 32);
            let scale = if bits == 32 {
                2_147_483_648.0_f32
            } else {
                (1_u64 << (bits - 1)) as f32
            };
            let mut ch_idx = 0usize;
            let mut cur_l = 0.0_f32;
            let mut cur_r = 0.0_f32;
            for sample_res in reader.samples::<i32>() {
                let raw = sample_res.map_err(|e| format!("WAV decode error: {e}"))?;
                let s = (raw as f32 / scale).clamp(-1.0, 1.0);
                if ch_idx == 0 {
                    cur_l = s;
                    if channels == 1 {
                        cur_r = s;
                    }
                } else if ch_idx == 1 {
                    cur_r = s;
                }
                ch_idx += 1;
                if ch_idx == channels {
                    left.push(cur_l);
                    right.push(cur_r);
                    ch_idx = 0;
                    if left.len() >= max_frames {
                        break;
                    }
                }
            }
        }
    }

    if left.is_empty() {
        return Err("WAV file contains no audio samples".to_string());
    }

    let dst_sr = target_sample_rate.max(8000.0);
    let (final_l, final_r, final_sr) = if (src_sr - dst_sr).abs() > 1.0 {
        let (rl, rr) = resample_stereo(&left, &right, src_sr, dst_sr);
        (rl, rr, dst_sr)
    } else {
        (left, right, src_sr)
    };

    Ok(AudioClip {
        left: final_l,
        right: final_r,
        sample_rate: final_sr,
        name,
        capture_origin_samples: 0,
    })
}

pub fn encode_wav_24bit(left: &[f32], right: &[f32], sample_rate: f32) -> Result<Vec<u8>, String> {
    let n = left.len().min(right.len());
    let spec = WavSpec {
        channels: 2,
        sample_rate: sample_rate.round().max(8000.0) as u32,
        bits_per_sample: 24,
        sample_format: SampleFormat::Int,
    };

    let mut cursor = Cursor::new(Vec::with_capacity(n * 6 + 64));
    {
        let mut writer =
            WavWriter::new(&mut cursor, spec).map_err(|e| format!("WAV writer init error: {e}"))?;
        const SCALE_24: f32 = 8_388_607.0;
        for i in 0..n {
            let l = (left[i].clamp(-1.0, 1.0) * SCALE_24).round() as i32;
            let r = (right[i].clamp(-1.0, 1.0) * SCALE_24).round() as i32;
            writer
                .write_sample(l)
                .map_err(|e| format!("WAV write L error: {e}"))?;
            writer
                .write_sample(r)
                .map_err(|e| format!("WAV write R error: {e}"))?;
        }
        writer
            .finalize()
            .map_err(|e| format!("WAV finalize error: {e}"))?;
    }
    Ok(cursor.into_inner())
}

pub fn encode_clip_base64(clip: &AudioClip) -> Option<String> {
    if clip.is_empty() || clip.duration_sec() > 90.0 {
        return None;
    }
    encode_wav_24bit(&clip.left, &clip.right, clip.sample_rate)
        .ok()
        .map(|bytes| BASE64_STD.encode(bytes))
}

pub fn decode_clip_base64(
    b64: &str,
    name: String,
    target_sample_rate: f32,
) -> Result<AudioClip, String> {
    let bytes = BASE64_STD
        .decode(b64.as_bytes())
        .map_err(|e| format!("Base64 decode error: {e}"))?;
    decode_wav_bytes(&bytes, name, target_sample_rate)
}

fn cache_dir_path() -> std::path::PathBuf {
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vantal")
        .join("cache");

    #[cfg(not(target_os = "windows"))]
    let dir = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".config").join("Vantal").join("cache"))
        .unwrap_or_else(|| std::env::temp_dir().join("Vantal").join("cache"));

    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn persist_clip(clip: &AudioClip) -> (Option<String>, Option<String>) {
    if clip.is_empty() {
        return (None, None);
    }
    if clip.duration_sec() <= 90.0 {
        return (encode_clip_base64(clip), None);
    }
    let Ok(bytes) = encode_wav_24bit(&clip.left, &clip.right, clip.sample_rate) else {
        return (None, None);
    };
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    bytes.hash(&mut hasher);
    let hash = hasher.finish();
    let path = cache_dir_path().join(format!("clip_{hash:016x}_{}.wav", clip.len()));
    if path.exists() || std::fs::write(&path, bytes).is_ok() {
        (None, Some(path.to_string_lossy().into_owned()))
    } else {
        (None, None)
    }
}

pub fn load_clip_from_cache(
    path: &str,
    name: String,
    target_sample_rate: f32,
) -> Result<AudioClip, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("Cache read error: {e}"))?;
    decode_wav_bytes(&bytes, name, target_sample_rate)
}

pub fn prune_old_cache_files(max_age_days: u64) {
    let dir = cache_dir_path();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let max_age = std::time::Duration::from_secs(max_age_days.saturating_mul(86_400));
    let now = std::time::SystemTime::now();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("wav") {
            continue;
        }
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                if let Ok(age) = now.duration_since(modified) {
                    if age > max_age {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
        }
    }
}

pub fn resample_stereo(
    left: &[f32],
    right: &[f32],
    src_sr: f32,
    dst_sr: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = left.len().min(right.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    let ratio = (dst_sr as f64) / (src_sr as f64);
    let out_len = ((n as f64) * ratio).round().max(1.0) as usize;
    let mut out_l = Vec::with_capacity(out_len);
    let mut out_r = Vec::with_capacity(out_len);
    let step = (src_sr as f64) / (dst_sr as f64);

    for i in 0..out_len {
        let pos = (i as f64) * step;
        out_l.push(read_interpolated(left, pos));
        out_r.push(read_interpolated(right, pos));
    }
    (out_l, out_r)
}


fn presets_file_path() -> std::path::PathBuf {
    #[cfg(target_os = "windows")]
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Vantal");

    #[cfg(not(target_os = "windows"))]
    let dir = std::env::var_os("HOME")
        .map(|h| std::path::PathBuf::from(h).join(".config").join("Vantal"))
        .unwrap_or_else(|| std::env::temp_dir().join("Vantal"));

    let _ = std::fs::create_dir_all(&dir);
    dir.join("presets.json")
}

pub fn load_all_presets() -> Vec<EffectPreset> {
    let mut list = factory_presets();
    let path = presets_file_path();
    if let Ok(raw) = std::fs::read_to_string(path) {
        if let Ok(user_presets) = serde_json::from_str::<Vec<EffectPreset>>(&raw) {
            for mut p in user_presets {
                p.factory = false;
                p.params = p.params.clamped(p.effect);
                if !p.name.trim().is_empty() {
                    list.push(p);
                }
            }
        }
    }
    list
}

pub fn save_user_presets(all: &[EffectPreset]) {
    let user_only: Vec<&EffectPreset> = all.iter().filter(|p| !p.factory).collect();
    if let Ok(json) = serde_json::to_string_pretty(&user_only) {
        let _ = std::fs::write(presets_file_path(), json);
    }
}
