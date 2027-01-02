use std::collections::HashMap;
use std::sync::atomic::{
    AtomicBool, AtomicI64, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering,
};
use std::sync::{Arc, Weak};
use std::thread;
use std::time::{Duration, Instant};

use crossbeam_channel::{bounded, unbounded, Receiver, RecvTimeoutError, Sender};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};

use crate::dsp::effects::{render_effect_stems, render_timeline};
use crate::model::{compute_lane_count, EffectParams, EffectPreset, EffectRegion, EffectType, PlaybackMode, MAX_FREE_LANES, MIN_FREE_LANES};
use crate::platform::drag_out::{drag_out_rendered_wav, drag_out_stems, export_rendered_wav, export_stems_folder};
use crate::state::{
    decode_clip_base64, decode_wav_bytes, load_clip_from_cache, persist_clip,
    prune_old_cache_files, save_user_presets, AudioClip,
    CaptureChunk, EngineState, RenderedAudio, UndoEntry, VantalParams, MAX_CAPTURE_SECONDS, PEAK_BIN_SIZE,
};

const RENDER_DEBOUNCE_MS: u64 = 20;
const MIN_REGION_SEC: f64 = 0.04;

pub const MODE_SOLO: u8 = 0;
pub const MODE_WITH_SONG: u8 = 1;

#[derive(Debug, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum UiCommand {
    AddRegion {
        effect: EffectType,
        start_sec: f64,
        end_sec: f64,
        #[serde(default)]
        lane: usize,
    },
    UpdateRegion {
        id: u64,
        start_sec: f64,
        end_sec: f64,
        #[serde(default)]
        lane: Option<usize>,
        #[serde(default)]
        push_undo: bool,
    },
    UpdateRegionParams {
        id: u64,
        params: EffectParams,
        #[serde(default)]
        push_undo: bool,
    },
    UpdateBrushParams {
        effect: EffectType,
        params: EffectParams,
    },
    SelectRegion {
        id: Option<u64>,
    },
    SelectBrush {
        effect: EffectType,
    },
    DuplicateRegion {
        id: u64,
    },
    DeleteRegion {
        id: u64,
    },
    ToggleBypassRegion {
        id: u64,
    },
    SetBpm {
        bpm: f64,
    },
    SetSnap {
        snap: bool,
    },
    SetMode {
        mode: PlaybackMode,
    },
    TogglePlay,
    Stop,
    Seek {
        time_sec: f64,
    },
    AuditionRegion {
        id: u64,
    },
    StartCapture,
    StopCapture,
    Undo,
    Redo,
    ClearRegions,
    ClearAudio,
    UpdateRegionEnvelope {
        id: u64,
        gain_db: f32,
        fade_in_frac: f32,
        fade_out_frac: f32,
        #[serde(default)]
        push_undo: bool,
    },
    SetBeatParams {
        gain: f32,
        muted: bool,
    },
    ClearBeat,
    SavePreset {
        name: String,
        effect: EffectType,
        params: EffectParams,
    },
    DeletePreset {
        name: String,
        effect: EffectType,
    },
    AudioDeleteRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioTrimRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioSilenceRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioNormalizeRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioReverseRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioFadeInRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioFadeOutRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioAutoTrimSilence,
    AudioCopyRange {
        start_sec: f64,
        end_sec: f64,
    },
    AudioPasteAt {
        time_sec: f64,
    },
    DragOutSelection {
        start_sec: f64,
        end_sec: f64,
    },
    ToggleLaneMute {
        lane: usize,
    },
    ToggleLaneSolo {
        lane: usize,
    },
    SetGlobalBypass {
        bypassed: bool,
    },
    SetLoop {
        enabled: bool,
        start_sec: f64,
        end_sec: f64,
    },
    ExportWav,
    DragOutWav,
    ExportStems,
    DragOutStems,
}

#[derive(Debug, Serialize)]
pub struct StateResponse {
    pub regions: Vec<EffectRegion>,
    pub selected_region_id: Option<u64>,
    pub active_brush: EffectType,
    pub brush_defaults: HashMap<EffectType, EffectParams>,
    pub bpm: f64,
    pub snap: bool,
    pub mode: PlaybackMode,
    pub playing: bool,
    pub auditioning: bool,
    pub is_capturing: bool,
    pub is_capture_armed: bool,
    pub capture_sec: f64,
    pub is_rendering: bool,
    pub rendered_gen: u64,
    pub playhead_sec: f64,
    pub duration_sec: f64,
    pub source_duration_sec: f64,
    pub sample_rate: f32,
    pub audio_name: String,
    pub has_audio: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub lane_count: usize,
    pub muted_lanes: Vec<usize>,
    pub solo_lanes: Vec<usize>,
    pub global_bypass: bool,
    pub loop_enabled: bool,
    pub loop_start_sec: f64,
    pub loop_end_sec: f64,
    pub has_audio_clipboard: bool,
    pub has_beat: bool,
    pub beat_name: String,
    pub beat_duration_sec: f64,
    pub beat_gain: f32,
    pub beat_muted: bool,
    pub beat_gen: u64,
    pub presets: Vec<EffectPreset>,
    pub status_message: String,
    pub last_export_path: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct PeaksResponse {
    pub generation: u64,
    pub bin_size: usize,
    pub sample_rate: f32,
    pub total_samples: usize,
    pub duration_sec: f64,
    pub peaks: Vec<f32>,
    pub peak_tones: Vec<f32>,
}

pub struct SharedState {
    pub params: Arc<VantalParams>,
    pub engine: Mutex<EngineState>,
    pub rendered: RwLock<Arc<RenderedAudio>>,
    pub rendered_gen: AtomicU64,
    pub is_rendering: AtomicBool,

    render_tx: Sender<()>,
    pub garbage_tx: Sender<Arc<RenderedAudio>>,

    pub beat_clip: RwLock<Arc<AudioClip>>,
    pub beat_gen: AtomicU64,
    pub beat_gain_bits: AtomicU32,
    pub beat_muted: AtomicBool,
    pub beat_garbage_tx: Sender<Arc<AudioClip>>,
    pub beat_peaks: RwLock<Vec<f32>>,
    pub beat_peaks_bin_size: AtomicUsize,

    pub capture_tx: Mutex<Option<Sender<CaptureChunk>>>,
    pub is_capturing: AtomicBool,
    pub capture_recording_active: AtomicBool,
    pub capture_synced_to_host: AtomicBool,
    pub capture_auto_stop: AtomicBool,
    pub captured_samples: AtomicUsize,
    pub capture_origin_samples: AtomicI64,

    pub host_sample_rate: AtomicU32,
    pub host_bpm_bits: AtomicU64,
    pub host_playing: AtomicBool,
    pub host_pos_samples: AtomicI64,

    pub solo_playing: AtomicBool,
    pub playhead_samples: AtomicUsize,
    pub seek_request: AtomicI64,

    pub audition_active: AtomicBool,
    pub audition_start: AtomicUsize,
    pub audition_end: AtomicUsize,
    pub playback_mode: AtomicU8,
    pub global_bypass: AtomicBool,
    pub loop_enabled: AtomicBool,
    pub loop_start: AtomicUsize,
    pub loop_end: AtomicUsize,
}

impl SharedState {
    pub fn new(params: Arc<VantalParams>) -> Arc<Self> {
        let initial_sr = 44100.0_f32;
        let (render_tx, render_rx) = unbounded::<()>();
        let (garbage_tx, garbage_rx) = unbounded::<Arc<RenderedAudio>>();
        let (beat_garbage_tx, beat_garbage_rx) = unbounded::<Arc<AudioClip>>();

        let shared = Arc::new(Self {
            params,
            engine: Mutex::new(EngineState::new(initial_sr)),
            rendered: RwLock::new(Arc::new(RenderedAudio::empty(initial_sr))),
            rendered_gen: AtomicU64::new(0),
            is_rendering: AtomicBool::new(false),
            render_tx,
            garbage_tx,
            beat_clip: RwLock::new(Arc::new(AudioClip::empty(initial_sr))),
            beat_gen: AtomicU64::new(0),
            beat_gain_bits: AtomicU32::new(0.70_f32.to_bits()),
            beat_muted: AtomicBool::new(false),
            beat_garbage_tx,
            beat_peaks: RwLock::new(Vec::new()),
            beat_peaks_bin_size: AtomicUsize::new(PEAK_BIN_SIZE),
            capture_tx: Mutex::new(None),
            is_capturing: AtomicBool::new(false),
            capture_recording_active: AtomicBool::new(false),
            capture_synced_to_host: AtomicBool::new(false),
            capture_auto_stop: AtomicBool::new(false),
            captured_samples: AtomicUsize::new(0),
            capture_origin_samples: AtomicI64::new(0),
            host_sample_rate: AtomicU32::new(initial_sr.to_bits()),
            host_bpm_bits: AtomicU64::new(120.0_f64.to_bits()),
            host_playing: AtomicBool::new(false),
            host_pos_samples: AtomicI64::new(0),
            solo_playing: AtomicBool::new(false),
            playhead_samples: AtomicUsize::new(0),
            seek_request: AtomicI64::new(-1),
            audition_active: AtomicBool::new(false),
            audition_start: AtomicUsize::new(0),
            audition_end: AtomicUsize::new(0),
            playback_mode: AtomicU8::new(MODE_SOLO),
            global_bypass: AtomicBool::new(false),
            loop_enabled: AtomicBool::new(false),
            loop_start: AtomicUsize::new(0),
            loop_end: AtomicUsize::new(0),
        });

        RenderWorker::spawn(Arc::downgrade(&shared), render_rx, garbage_rx, beat_garbage_rx);
        shared
    }

    pub fn sample_rate(&self) -> f32 {
        f32::from_bits(self.host_sample_rate.load(Ordering::Relaxed)).max(8000.0)
    }

    pub fn host_bpm(&self) -> f64 {
        let b = f64::from_bits(self.host_bpm_bits.load(Ordering::Relaxed));
        if b.is_finite() && (40.0..=240.0).contains(&b) {
            (b * 10.0).round() / 10.0
        } else {
            120.0
        }
    }

    pub fn set_host_sample_rate(&self, sr: f32) {
        let safe_sr = sr.max(8000.0);
        self.host_sample_rate
            .store(safe_sr.to_bits(), Ordering::Relaxed);
    }

    pub fn request_render(&self) {
        self.is_rendering.store(true, Ordering::Release);
        let _ = self.render_tx.send(());
    }

    pub fn hydrate_from_params_if_needed(&self) {
        let persisted = {
            let Ok(mut guard) = self.params.project_state.lock() else {
                return;
            };
            if guard.hydrated {
                return;
            }
            guard.hydrated = true;
            guard.clone()
        };

        let sr = self.sample_rate();
        let decoded_clip = match (
            persisted.audio_wav_b64.as_deref(),
            persisted.audio_cache_path.as_deref(),
        ) {
            (Some(b64), _) if !b64.is_empty() => {
                decode_clip_base64(b64, persisted.audio_name.clone(), sr).ok()
            }
            (_, Some(path)) if !path.is_empty() => {
                load_clip_from_cache(path, persisted.audio_name.clone(), sr).ok()
            }
            _ => None,
        }
        .map(|mut clip| {
            clip.capture_origin_samples = persisted.capture_origin_samples;
            clip
        });

        let mut engine = self.engine.lock();
        engine.snapshot = persisted.snapshot;
        engine.snapshot.bpm = engine.snapshot.bpm.clamp(40.0, 240.0);
        engine.lane_count = compute_lane_count(&engine.snapshot.regions);
        engine.mode = persisted.mode;
        engine.undo_stack.clear();
        engine.redo_stack.clear();
        engine.selected_region_id = None;

        if let Some(clip) = decoded_clip {
            engine.source = Arc::new(clip);
            engine.cached_wav_b64 = persisted.audio_wav_b64;
            engine.cached_audio_path = persisted.audio_cache_path;
            engine.status_message = format!("Restored {}", engine.source.name);
        } else {
            engine.source = Arc::new(AudioClip::empty(sr));
            engine.cached_wav_b64 = None;
            engine.cached_audio_path = None;
            if persisted.audio_cache_path.is_some() {
                engine.status_message = "Cached audio file missing — re-import WAV".to_string();
            }
        }

        let mode_byte = match engine.mode {
            PlaybackMode::Solo => MODE_SOLO,
            PlaybackMode::WithSong => MODE_WITH_SONG,
        };
        self.playback_mode.store(mode_byte, Ordering::Relaxed);
        self.capture_origin_samples
            .store(persisted.capture_origin_samples, Ordering::Relaxed);
        drop(engine);

        self.request_render();
    }

    pub fn load_wav_bytes(&self, bytes: &[u8], filename: String) -> Result<StateResponse, String> {
        self.hydrate_from_params_if_needed();
        if self.is_capturing.load(Ordering::Acquire) {
            self.stop_capture();
        }

        let sr = self.sample_rate();
        let clean_name = if filename.trim().is_empty() {
            "imported.wav".to_string()
        } else {
            filename.trim().to_string()
        };

        let clip = decode_wav_bytes(bytes, clean_name.clone(), sr)?;
        let dur = clip.duration_sec();
        let (cached_b64, cached_path) = persist_clip(&clip);

        {
            let mut engine = self.engine.lock();
            engine.push_undo();
            engine.snapshot.regions.retain_mut(|r| {
                if r.start_sec >= dur - MIN_REGION_SEC {
                    return false;
                }
                r.end_sec = r.end_sec.min(dur);
                r.end_sec - r.start_sec >= MIN_REGION_SEC
            });
            engine.lane_count = compute_lane_count(&engine.snapshot.regions);
            if !engine.bpm_manual_override {
                engine.snapshot.bpm = self.host_bpm();
            }
            engine.source = Arc::new(clip);
            engine.cached_wav_b64 = cached_b64;
            engine.cached_audio_path = cached_path;
            engine.status_message = format!("Loaded {clean_name} ({dur:.2}s)");
            engine.sync_to_params(&self.params, true);
        }

        self.capture_origin_samples.store(0, Ordering::Relaxed);
        self.solo_playing.store(false, Ordering::Relaxed);
        self.audition_active.store(false, Ordering::Relaxed);
        self.playhead_samples.store(0, Ordering::Relaxed);
        self.seek_request.store(0, Ordering::Relaxed);
        self.request_render();

        Ok(self.build_state_response())
    }

    pub fn load_beat_bytes(&self, bytes: &[u8], filename: String) -> Result<StateResponse, String> {
        self.hydrate_from_params_if_needed();
        let sr = self.sample_rate();
        let clean_name = if filename.trim().is_empty() { "beat.wav".to_string() } else { filename.trim().to_string() };
        let clip = decode_wav_bytes(bytes, clean_name.clone(), sr)?;
        let dur = clip.duration_sec();
        let len = clip.len();
        let bin_size = (len / 8_192).max(PEAK_BIN_SIZE);
        let peaks = compute_peaks(&clip.left, &clip.right, bin_size);
        let arc_clip = Arc::new(clip);
        { *self.beat_clip.write() = arc_clip.clone(); }
        { *self.beat_peaks.write() = peaks; }
        self.beat_peaks_bin_size.store(bin_size, Ordering::Relaxed);
        let next_gen = self.beat_gen.load(Ordering::Relaxed) + 1;
        self.beat_gen.store(next_gen, Ordering::Release);
        {
            let mut engine = self.engine.lock();
            engine.beat = arc_clip;
            engine.beat_muted = false;
            engine.status_message = format!("Loaded reference beat {clean_name} ({dur:.1}s)");
        }
        self.beat_muted.store(false, Ordering::Release);
        Ok(self.build_state_response())
    }

    pub fn start_capture(self: &Arc<Self>) {
        if self.is_capturing.swap(true, Ordering::AcqRel) {
            return;
        }

        self.solo_playing.store(false, Ordering::Relaxed);
        self.audition_active.store(false, Ordering::Relaxed);
        self.captured_samples.store(0, Ordering::Relaxed);
        self.capture_recording_active.store(true, Ordering::Release);
        self.capture_synced_to_host.store(false, Ordering::Release);
        self.capture_auto_stop.store(false, Ordering::Release);

        let origin = self.host_pos_samples.load(Ordering::Relaxed).max(0);
        self.capture_origin_samples.store(origin, Ordering::Relaxed);

        let sr = self.sample_rate();
        let max_samples = (MAX_CAPTURE_SECONDS * sr as f64) as usize;
        // 2048 * 512 samples ~= 21 seconds of lock-free ring buffer headroom at 48 kHz
        let (tx, rx) = bounded::<CaptureChunk>(2048);

        {
            let mut guard = self.capture_tx.lock();
            *guard = Some(tx);
        }
        {
            let mut engine = self.engine.lock();
            engine.status_message =
                "Recording live audio now — press Stop (or C) when finished".to_string();
        }

        let weak = Arc::downgrade(self);
        let _ = thread::Builder::new()
            .name("vantal-capture".to_string())
            .spawn(move || {
                let mut left: Vec<f32> = Vec::with_capacity((sr * 16.0) as usize);
                let mut right: Vec<f32> = Vec::with_capacity((sr * 16.0) as usize);

                loop {
                    match rx.recv_timeout(Duration::from_millis(40)) {
                        Ok(chunk) => {
                            let avail = max_samples.saturating_sub(left.len());
                            if avail == 0 {
                                break;
                            }
                            let take = chunk.len.min(avail);
                            left.extend_from_slice(&chunk.left[..take]);
                            right.extend_from_slice(&chunk.right[..take]);

                            if let Some(shared) = weak.upgrade() {
                                shared.captured_samples.store(left.len(), Ordering::Relaxed);
                            } else {
                                return;
                            }

                            if left.len() >= max_samples {
                                break;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {
                            let Some(shared) = weak.upgrade() else {
                                return;
                            };
                            if shared.capture_auto_stop.load(Ordering::Acquire) {
                                // Drain any buffered chunks before finalizing
                                while let Ok(chunk) = rx.try_recv() {
                                    let avail = max_samples.saturating_sub(left.len());
                                    if avail == 0 {
                                        break;
                                    }
                                    let take = chunk.len.min(avail);
                                    left.extend_from_slice(&chunk.left[..take]);
                                    right.extend_from_slice(&chunk.right[..take]);
                                }
                                break;
                            }
                        }
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }

                if let Some(shared) = weak.upgrade() {
                    {
                        let mut guard = shared.capture_tx.lock();
                        *guard = None;
                    }

                    if left.len() > 64 {
                        // Mark rendering before clearing capture flag so UI transitions seamlessly
                        shared.is_rendering.store(true, Ordering::Release);
                        shared.capture_recording_active.store(false, Ordering::Release);
                        shared.capture_synced_to_host.store(false, Ordering::Release);
                        shared.capture_auto_stop.store(false, Ordering::Release);
                        shared.is_capturing.store(false, Ordering::Release);

                        let capture_origin =
                            shared.capture_origin_samples.load(Ordering::Relaxed);
                        let clip = AudioClip {
                            left,
                            right,
                            sample_rate: sr,
                            name: "Captured Audio".to_string(),
                            capture_origin_samples: capture_origin,
                        };
                        let dur = clip.duration_sec();
                        let (b64, cached_path) = persist_clip(&clip);

                        {
                            let mut engine = shared.engine.lock();
                            engine.push_undo();
                            engine.snapshot.regions.clear();
                            engine.selected_region_id = None;
                            engine.lane_count = MIN_FREE_LANES;
                            if !engine.bpm_manual_override {
                                engine.snapshot.bpm = shared.host_bpm();
                            }
                            engine.source = Arc::new(clip);
                            engine.cached_wav_b64 = b64;
                            engine.cached_audio_path = cached_path;
                            let mins = (dur / 60.0).floor() as u64;
                            let rem = dur - (mins as f64) * 60.0;
                            engine.status_message = if mins > 0 {
                                format!("Captured {mins}:{rem:04.1} ({dur:.1}s)")
                            } else {
                                format!("Captured {dur:.2}s")
                            };
                            engine.sync_to_params(&shared.params, true);
                        }

                        shared.playhead_samples.store(0, Ordering::Relaxed);
                        shared.seek_request.store(0, Ordering::Relaxed);
                        shared.request_render();
                    } else {
                        shared.capture_recording_active.store(false, Ordering::Release);
                        shared.capture_synced_to_host.store(false, Ordering::Release);
                        shared.capture_auto_stop.store(false, Ordering::Release);
                        shared.is_capturing.store(false, Ordering::Release);
                        let mut engine = shared.engine.lock();
                        engine.status_message = "Capture cancelled (no audio)".to_string();
                    }
                }
            });
    }

    pub fn stop_capture(&self) {
        let mut guard = self.capture_tx.lock();
        *guard = None;
        self.capture_auto_stop.store(true, Ordering::Release);
    }

    pub fn handle_command(self: &Arc<Self>, cmd: UiCommand) -> Result<StateResponse, String> {
        self.hydrate_from_params_if_needed();

        let mut needs_render = false;
        let mut needs_persist = false;

        match cmd {
            UiCommand::AddRegion {
                effect,
                start_sec,
                end_sec,
                lane,
            } => {
                let mut engine = self.engine.lock();
                let dur = engine.source.duration_sec();
                if dur <= MIN_REGION_SEC {
                    return Err("Load or capture audio before painting regions".to_string());
                }
                let s = start_sec.min(end_sec).clamp(0.0, dur - MIN_REGION_SEC);
                let e = start_sec.max(end_sec).clamp(s + MIN_REGION_SEC, dur);
                let clamped_lane = lane.min(MAX_FREE_LANES - 1);

                engine.push_undo();
                let id = engine.snapshot.next_region_id;
                engine.snapshot.next_region_id += 1;
                let params = engine
                    .brush_defaults
                    .get(&effect)
                    .cloned()
                    .unwrap_or_else(|| effect.default_params())
                    .clamped(effect);

                engine.snapshot.regions.push(EffectRegion {
                    id,
                    effect,
                    start_sec: s,
                    end_sec: e,
                    lane: clamped_lane,
                    params,
                    bypassed: false,
                    gain_db: 0.0,
                    fade_in_frac: 0.0,
                    fade_out_frac: 0.0,
                });
                engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                engine.selected_region_id = Some(id);
                engine.active_brush = effect;
                engine.status_message = format!("Added {} ({s:.2}s – {e:.2}s)", effect.name());
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::UpdateRegion {
                id,
                start_sec,
                end_sec,
                lane,
                push_undo,
            } => {
                let mut engine = self.engine.lock();
                let dur = engine.source.duration_sec();
                if dur <= MIN_REGION_SEC {
                    return Ok(self.build_state_response());
                }
                if push_undo {
                    engine.push_undo();
                }
                if let Some(region) = engine.snapshot.regions.iter_mut().find(|r| r.id == id) {
                    let s = start_sec.min(end_sec).clamp(0.0, dur - MIN_REGION_SEC);
                    let e = start_sec.max(end_sec).clamp(s + MIN_REGION_SEC, dur);
                    region.start_sec = s;
                    region.end_sec = e;
                    if let Some(l) = lane {
                        region.lane = l.min(MAX_FREE_LANES - 1);
                    }
                    engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::UpdateRegionParams {
                id,
                params,
                push_undo,
            } => {
                let mut engine = self.engine.lock();
                if push_undo {
                    engine.push_undo();
                }
                if let Some(region) = engine.snapshot.regions.iter_mut().find(|r| r.id == id) {
                    let clamped = params.clamped(region.effect);
                    region.params = clamped.clone();
                    let eff = region.effect;
                    engine.brush_defaults.insert(eff, clamped);
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::UpdateBrushParams { effect, params } => {
                let mut engine = self.engine.lock();
                engine.brush_defaults.insert(effect, params.clamped(effect));
            }

            UiCommand::SelectRegion { id } => {
                let mut engine = self.engine.lock();
                if let Some(rid) = id {
                    if let Some(r) = engine.snapshot.regions.iter().find(|r| r.id == rid) {
                        engine.active_brush = r.effect;
                        engine.selected_region_id = Some(rid);
                    } else {
                        engine.selected_region_id = None;
                    }
                } else {
                    engine.selected_region_id = None;
                }
            }

            UiCommand::SelectBrush { effect } => {
                let mut engine = self.engine.lock();
                engine.active_brush = effect;
                engine.selected_region_id = None;
            }

            UiCommand::DuplicateRegion { id } => {
                let mut engine = self.engine.lock();
                let dur = engine.source.duration_sec();
                if let Some(orig) = engine.snapshot.regions.iter().find(|r| r.id == id).cloned() {
                    let len = (orig.end_sec - orig.start_sec).max(MIN_REGION_SEC);
                    let mut new_start = orig.end_sec;
                    let mut new_end = new_start + len;
                    if new_end > dur {
                        new_start = (orig.start_sec + 0.08).min((dur - len).max(0.0));
                        new_end = (new_start + len).min(dur);
                    }
                    if new_end - new_start >= MIN_REGION_SEC {
                        engine.push_undo();
                        let new_id = engine.snapshot.next_region_id;
                        engine.snapshot.next_region_id += 1;
                        let mut dup = orig;
                        dup.id = new_id;
                        dup.start_sec = new_start;
                        dup.end_sec = new_end;
                        engine.snapshot.regions.push(dup);
                        engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                        engine.selected_region_id = Some(new_id);
                        engine.status_message = "Duplicated region".to_string();
                        needs_render = true;
                        needs_persist = true;
                    }
                }
            }

            UiCommand::DeleteRegion { id } => {
                let mut engine = self.engine.lock();
                if engine.snapshot.regions.iter().any(|r| r.id == id) {
                    engine.push_undo();
                    engine.snapshot.regions.retain(|r| r.id != id);
                    engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                    if engine.selected_region_id == Some(id) {
                        engine.selected_region_id = None;
                    }
                    engine.status_message = "Deleted region".to_string();
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::ToggleBypassRegion { id } => {
                let mut engine = self.engine.lock();
                if let Some(idx) = engine.snapshot.regions.iter().position(|r| r.id == id) {
                    engine.push_undo();
                    engine.snapshot.regions[idx].bypassed = !engine.snapshot.regions[idx].bypassed;
                    let state_str = if engine.snapshot.regions[idx].bypassed {
                        "Bypassed region"
                    } else {
                        "Enabled region"
                    };
                    engine.status_message = state_str.to_string();
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::SetBpm { bpm } => {
                let clean = if bpm.is_finite() {
                    bpm.clamp(40.0, 240.0)
                } else {
                    120.0
                };
                let mut engine = self.engine.lock();
                engine.bpm_manual_override = true;
                if (engine.snapshot.bpm - clean).abs() > 1e-3 {
                    engine.snapshot.bpm = (clean * 10.0).round() / 10.0;
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::SetSnap { snap } => {
                let mut engine = self.engine.lock();
                engine.snapshot.snap = snap;
                needs_persist = true;
            }

            UiCommand::SetMode { mode } => {
                let mut engine = self.engine.lock();
                engine.mode = mode;
                let byte = match mode {
                    PlaybackMode::Solo => MODE_SOLO,
                    PlaybackMode::WithSong => MODE_WITH_SONG,
                };
                self.playback_mode.store(byte, Ordering::Relaxed);
                if mode == PlaybackMode::WithSong {
                    self.solo_playing.store(false, Ordering::Relaxed);
                }
                needs_persist = true;
            }

            UiCommand::TogglePlay => {
                let has_audio = self.rendered.read().len() > 0;
                if has_audio {
                    self.audition_active.store(false, Ordering::Relaxed);
                    let was = self.solo_playing.load(Ordering::Relaxed);
                    self.solo_playing.store(!was, Ordering::Relaxed);
                }
            }

            UiCommand::Stop => {
                self.solo_playing.store(false, Ordering::Relaxed);
                self.audition_active.store(false, Ordering::Relaxed);
                self.playhead_samples.store(0, Ordering::Relaxed);
                self.seek_request.store(0, Ordering::Relaxed);
            }

            UiCommand::Seek { time_sec } => {
                let sr = self.sample_rate() as f64;
                let rendered_len = self.rendered.read().len();
                let sample = ((time_sec.max(0.0) * sr).round() as usize)
                    .min(rendered_len.saturating_sub(1));
                self.playhead_samples.store(sample, Ordering::Relaxed);
                self.seek_request.store(sample as i64, Ordering::Relaxed);
            }

            UiCommand::AuditionRegion { id } => {
                let sr = self.sample_rate() as f64;
                let rendered_len = self.rendered.read().len();
                let region_opt = {
                    let engine = self.engine.lock();
                    engine.snapshot.regions.iter().find(|r| r.id == id).cloned()
                };
                if let Some(region) = region_opt {
                    if rendered_len > 0 {
                        let bpm_now = {
                            let engine = self.engine.lock();
                            engine.snapshot.bpm
                        };
                        let pre_sec = if region.effect == EffectType::Stutter
                            && region.params.stutter_lead_in
                        {
                            region.params.rate.duration_secs(bpm_now)
                                * (region.params.repeats.clamp(1, 8) as f64)
                        } else if region.effect == EffectType::BackVerb {
                            0.45 + (region.params.reverb.clamp(0.0, 1.0) as f64) * 2.40
                        } else if region.effect == EffectType::Riser && region.params.riser_lead_in {
                            0.65 + (region.params.reverb.clamp(0.0, 1.0) as f64) * 3.10
                        } else {
                            0.0
                        };
                        let start = (((region.start_sec - pre_sec).max(0.0) * sr).round() as usize)
                            .min(rendered_len.saturating_sub(1));
                        let extra_tail = match region.effect {
                            EffectType::Throw | EffectType::Delay => (2.2 * sr) as usize,
                            EffectType::Shimmer => (3.2 * sr) as usize,
                            EffectType::Freeze => (2.6 * sr) as usize,
                            EffectType::Riser => {
                                if region.params.riser_lead_in {
                                    (0.55 * sr) as usize
                                } else {
                                    (1.5 * sr) as usize
                                }
                            }
                            EffectType::Stutter
                            | EffectType::Deep
                            | EffectType::High
                            | EffectType::Reverse
                            | EffectType::Underwater
                            | EffectType::Halftime
                            | EffectType::Harmonies
                            | EffectType::Formant
                            | EffectType::Granular
                            | EffectType::Orbit => {
                                if region.params.reverb > 0.05 {
                                    (1.6 * sr) as usize
                                } else {
                                    (0.15 * sr) as usize
                                }
                            }
                            _ => (0.15 * sr) as usize,
                        };
                        let end = (((region.end_sec * sr).round() as usize) + extra_tail)
                            .clamp(start + 1, rendered_len);

                        self.solo_playing.store(false, Ordering::Relaxed);
                        self.audition_start.store(start, Ordering::Relaxed);
                        self.audition_end.store(end, Ordering::Relaxed);
                        self.playhead_samples.store(start, Ordering::Relaxed);
                        self.audition_active.store(true, Ordering::Release);
                    }
                }
            }

            UiCommand::StartCapture => {
                self.start_capture();
            }

            UiCommand::StopCapture => {
                self.stop_capture();
            }

            UiCommand::Undo => {
                let mut engine = self.engine.lock();
                if let Some(prev) = engine.undo_stack.pop_back() {
                    let audio_changed = !Arc::ptr_eq(&engine.source, &prev.source);
                    let current = UndoEntry {
                        snapshot: std::mem::replace(&mut engine.snapshot, prev.snapshot),
                        source: std::mem::replace(&mut engine.source, prev.source),
                    };
                    engine.redo_stack.push_back(current);
                    engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                    if let Some(sel) = engine.selected_region_id {
                        if !engine.snapshot.regions.iter().any(|r| r.id == sel) {
                            engine.selected_region_id = None;
                        }
                    }
                    if audio_changed {
                        let (b64, cached_path) = persist_clip(&engine.source);
                        engine.cached_wav_b64 = b64;
                        engine.cached_audio_path = cached_path;
                        engine.sync_to_params(&self.params, true);
                    }
                    engine.status_message = "Undo".to_string();
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::Redo => {
                let mut engine = self.engine.lock();
                if let Some(next) = engine.redo_stack.pop_back() {
                    let audio_changed = !Arc::ptr_eq(&engine.source, &next.source);
                    let current = UndoEntry {
                        snapshot: std::mem::replace(&mut engine.snapshot, next.snapshot),
                        source: std::mem::replace(&mut engine.source, next.source),
                    };
                    engine.undo_stack.push_back(current);
                    engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                    if let Some(sel) = engine.selected_region_id {
                        if !engine.snapshot.regions.iter().any(|r| r.id == sel) {
                            engine.selected_region_id = None;
                        }
                    }
                    if audio_changed {
                        let (b64, cached_path) = persist_clip(&engine.source);
                        engine.cached_wav_b64 = b64;
                        engine.cached_audio_path = cached_path;
                        engine.sync_to_params(&self.params, true);
                    }
                    engine.status_message = "Redo".to_string();
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::ClearRegions => {
                let mut engine = self.engine.lock();
                if !engine.snapshot.regions.is_empty() {
                    engine.push_undo();
                    engine.snapshot.regions.clear();
                    engine.selected_region_id = None;
                    engine.lane_count = MIN_FREE_LANES;
                    engine.status_message = "Cleared all regions".to_string();
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::ClearAudio => {
                if self.is_capturing.load(Ordering::Acquire) {
                    self.stop_capture();
                }
                self.solo_playing.store(false, Ordering::Relaxed);
                self.audition_active.store(false, Ordering::Relaxed);
                self.playhead_samples.store(0, Ordering::Relaxed);
                self.seek_request.store(0, Ordering::Relaxed);
                self.capture_origin_samples.store(0, Ordering::Relaxed);

                let sr = self.sample_rate();
                {
                    let mut engine = self.engine.lock();
                    engine.snapshot.regions.clear();
                    engine.selected_region_id = None;
                    engine.lane_count = MIN_FREE_LANES;
                    engine.undo_stack.clear();
                    engine.redo_stack.clear();
                    engine.source = Arc::new(AudioClip::empty(sr));
                    engine.cached_wav_b64 = None;
                    engine.cached_audio_path = None;
                    engine.status_message =
                        "Audio removed — drop a .wav file or press Capture".to_string();
                    engine.sync_to_params(&self.params, true);
                }
                needs_render = true;
            }

            UiCommand::AudioDeleteRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 16 {
                    return Ok(self.build_state_response());
                }
                if total - (e_idx - s_idx) < 64 {
                    return Err("Cannot delete the entire clip (use Clear Audio instead)".to_string());
                }

                engine.push_undo();
                let new_len = total - (e_idx - s_idx);
                let mut left = Vec::with_capacity(new_len);
                let mut right = Vec::with_capacity(new_len);
                left.extend_from_slice(&src.left[..s_idx]);
                left.extend_from_slice(&src.left[e_idx..]);
                right.extend_from_slice(&src.right[..s_idx]);
                right.extend_from_slice(&src.right[e_idx..]);

                // 2 ms smooth splice fade at cut boundary to avoid clicks
                let fade = ((0.002 * sr) as usize).min(s_idx).min(new_len.saturating_sub(s_idx));
                for k in 0..fade {
                    let g = (k as f32) / (fade.max(1) as f32);
                    if s_idx > 0 && k < s_idx {
                        let i_before = s_idx - 1 - k;
                        left[i_before] *= g;
                        right[i_before] *= g;
                    }
                    let i_after = s_idx + k;
                    if i_after < new_len {
                        left[i_after] *= g;
                        right[i_after] *= g;
                    }
                }

                let removed_sec = (e_idx - s_idx) as f64 / sr as f64;
                let cut_s = s_idx as f64 / sr as f64;
                let cut_e = e_idx as f64 / sr as f64;
                let new_dur = new_len as f64 / sr as f64;

                let mut next_regions = Vec::with_capacity(engine.snapshot.regions.len());
                for mut r in engine.snapshot.regions.drain(..) {
                    if r.end_sec <= cut_s {
                        next_regions.push(r);
                    } else if r.start_sec >= cut_e {
                        r.start_sec = (r.start_sec - removed_sec).max(0.0);
                        r.end_sec = (r.end_sec - removed_sec).min(new_dur);
                        if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                            next_regions.push(r);
                        }
                    } else if r.start_sec < cut_s && r.end_sec > cut_e {
                        r.end_sec = (r.end_sec - removed_sec).min(new_dur);
                        if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                            next_regions.push(r);
                        }
                    } else if r.start_sec < cut_s {
                        r.end_sec = cut_s.min(new_dur);
                        if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                            next_regions.push(r);
                        }
                    } else if r.end_sec > cut_e {
                        r.start_sec = cut_s.min(new_dur);
                        r.end_sec = (r.end_sec - removed_sec).min(new_dur);
                        if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                            next_regions.push(r);
                        }
                    }
                }
                engine.snapshot.regions = next_regions;
                engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                if let Some(sel) = engine.selected_region_id {
                    if !engine.snapshot.regions.iter().any(|r| r.id == sel) {
                        engine.selected_region_id = None;
                    }
                }

                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Deleted {removed_sec:.2}s of audio");
                engine.sync_to_params(&self.params, true);
                let seek_s = s_idx.min(new_len.saturating_sub(1));
                self.playhead_samples.store(seek_s, Ordering::Relaxed);
                self.seek_request.store(seek_s as i64, Ordering::Relaxed);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioTrimRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 64 {
                    return Err("Selection too short to trim".to_string());
                }

                engine.push_undo();
                let mut left = src.left[s_idx..e_idx].to_vec();
                let mut right = src.right[s_idx..e_idx].to_vec();
                let new_len = left.len();
                let fade = ((0.002 * sr) as usize).min(new_len / 4);
                for k in 0..fade {
                    let g = k as f32 / fade.max(1) as f32;
                    left[k] *= g;
                    right[k] *= g;
                    let ri = new_len - 1 - k;
                    left[ri] *= g;
                    right[ri] *= g;
                }

                let trim_s = s_idx as f64 / sr as f64;
                let new_dur = new_len as f64 / sr as f64;
                let mut next_regions = Vec::with_capacity(engine.snapshot.regions.len());
                for mut r in engine.snapshot.regions.drain(..) {
                    r.start_sec = (r.start_sec - trim_s).clamp(0.0, new_dur);
                    r.end_sec = (r.end_sec - trim_s).clamp(0.0, new_dur);
                    if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                        next_regions.push(r);
                    }
                }
                engine.snapshot.regions = next_regions;
                engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                if let Some(sel) = engine.selected_region_id {
                    if !engine.snapshot.regions.iter().any(|r| r.id == sel) {
                        engine.selected_region_id = None;
                    }
                }

                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples + s_idx as i64,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Trimmed audio to {new_dur:.2}s");
                engine.sync_to_params(&self.params, true);
                self.playhead_samples.store(0, Ordering::Relaxed);
                self.seek_request.store(0, Ordering::Relaxed);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioSilenceRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }

                engine.push_undo();
                let mut left = src.left.clone();
                let mut right = src.right.clone();
                let fade = ((0.003 * sr) as usize).min((e_idx - s_idx) / 2);
                for i in s_idx..e_idx {
                    let g = if i - s_idx < fade {
                        1.0 - ((i - s_idx) as f32 / fade.max(1) as f32)
                    } else if e_idx - 1 - i < fade {
                        1.0 - ((e_idx - 1 - i) as f32 / fade.max(1) as f32)
                    } else {
                        0.0
                    };
                    left[i] *= g;
                    right[i] *= g;
                }

                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Silenced {:.2}s", (e_idx - s_idx) as f64 / sr as f64);
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioNormalizeRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }

                let mut peak = 0.0_f32;
                for i in s_idx..e_idx {
                    peak = peak.max(src.left[i].abs()).max(src.right[i].abs());
                }
                if peak < 1e-6 {
                    return Ok(self.build_state_response());
                }
                let target_gain = (0.966 / peak).clamp(0.1, 24.0);

                engine.push_undo();
                let mut left = src.left.clone();
                let mut right = src.right.clone();
                let fade = ((0.003 * sr) as usize).min((e_idx - s_idx) / 4);
                for i in s_idx..e_idx {
                    let blend = if fade > 0 && i - s_idx < fade {
                        (i - s_idx) as f32 / fade as f32
                    } else if fade > 0 && e_idx - 1 - i < fade {
                        (e_idx - 1 - i) as f32 / fade as f32
                    } else {
                        1.0
                    };
                    let g = 1.0 + (target_gain - 1.0) * blend;
                    left[i] = (left[i] * g).clamp(-1.0, 1.0);
                    right[i] = (right[i] * g).clamp(-1.0, 1.0);
                }

                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = "Normalized audio to -0.3 dBFS".to_string();
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioReverseRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }
                engine.push_undo();
                let mut left = src.left.clone();
                let mut right = src.right.clone();
                left[s_idx..e_idx].reverse();
                right[s_idx..e_idx].reverse();
                let fade = ((0.003 * sr) as usize).min((e_idx - s_idx) / 4);
                for k in 0..fade {
                    let g = k as f32 / fade.max(1) as f32;
                    left[s_idx + k] *= g;
                    right[s_idx + k] *= g;
                    left[e_idx - 1 - k] *= g;
                    right[e_idx - 1 - k] *= g;
                }
                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Reversed {:.2}s", (e_idx - s_idx) as f64 / sr as f64);
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioFadeInRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }
                engine.push_undo();
                let mut left = src.left.clone();
                let mut right = src.right.clone();
                let len = (e_idx - s_idx).max(1) as f32;
                for i in s_idx..e_idx {
                    let t = (i - s_idx) as f32 / len;
                    let g = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
                    left[i] *= g;
                    right[i] *= g;
                }
                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Applied Fade-In over {:.2}s", (e_idx - s_idx) as f64 / sr as f64);
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioFadeOutRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }
                engine.push_undo();
                let mut left = src.left.clone();
                let mut right = src.right.clone();
                let len = (e_idx - s_idx).max(1) as f32;
                for i in s_idx..e_idx {
                    let t = (i - s_idx) as f32 / len;
                    let g = 0.5 + 0.5 * (std::f32::consts::PI * t).cos();
                    left[i] *= g;
                    right[i] *= g;
                }
                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Applied Fade-Out over {:.2}s", (e_idx - s_idx) as f64 / sr as f64);
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioAutoTrimSilence => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                const THRESH: f32 = 0.004; // ~ -48 dBFS
                let margin = (0.008 * sr) as usize;
                let first = (0..total).find(|&i| src.left[i].abs() > THRESH || src.right[i].abs() > THRESH);
                let last = (0..total).rev().find(|&i| src.left[i].abs() > THRESH || src.right[i].abs() > THRESH);
                let (Some(f_idx), Some(l_idx)) = (first, last) else {
                    engine.status_message = "Clip is silent — nothing to trim".to_string();
                    return Ok(self.build_state_response());
                };
                let s_idx = f_idx.saturating_sub(margin);
                let e_idx = (l_idx + 1 + margin).min(total);
                if s_idx == 0 && e_idx == total {
                    engine.status_message = "No leading/trailing silence found".to_string();
                    return Ok(self.build_state_response());
                }
                if e_idx <= s_idx + 64 {
                    return Ok(self.build_state_response());
                }
                engine.push_undo();
                let mut left = src.left[s_idx..e_idx].to_vec();
                let mut right = src.right[s_idx..e_idx].to_vec();
                let fade = ((0.003 * sr) as usize).min(left.len() / 4);
                for k in 0..fade {
                    let g = k as f32 / fade.max(1) as f32;
                    left[k] *= g;
                    right[k] *= g;
                    let end_k = left.len() - 1 - k;
                    left[end_k] *= g;
                    right[end_k] *= g;
                }
                let shift_sec = s_idx as f64 / sr as f64;
                let new_dur = left.len() as f64 / sr as f64;
                let mut updated = Vec::with_capacity(engine.snapshot.regions.len());
                for mut r in engine.snapshot.regions.drain(..) {
                    r.start_sec = (r.start_sec - shift_sec).clamp(0.0, new_dur);
                    r.end_sec = (r.end_sec - shift_sec).clamp(0.0, new_dur);
                    if r.end_sec - r.start_sec >= MIN_REGION_SEC {
                        updated.push(r);
                    }
                }
                engine.snapshot.regions = updated;
                engine.lane_count = compute_lane_count(&engine.snapshot.regions);
                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Auto-trimmed silence ({:.2}s remaining)", new_dur);
                engine.sync_to_params(&self.params, true);
                self.playhead_samples.store(0, Ordering::Relaxed);
                self.seek_request.store(0, Ordering::Relaxed);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::AudioCopyRange { start_sec, end_sec } => {
                let mut engine = self.engine.lock();
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 64 {
                    return Err("No audio loaded".to_string());
                }
                let s_sec = start_sec.min(end_sec).max(0.0);
                let e_sec = start_sec.max(end_sec).min(src.duration_sec());
                let s_idx = ((s_sec * sr as f64).round() as usize).min(total);
                let e_idx = ((e_sec * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 8 {
                    return Ok(self.build_state_response());
                }
                let clip = AudioClip {
                    left: src.left[s_idx..e_idx].to_vec(),
                    right: src.right[s_idx..e_idx].to_vec(),
                    sample_rate: sr,
                    name: "Clipboard".to_string(),
                    capture_origin_samples: 0,
                };
                let dur = clip.duration_sec();
                engine.audio_clipboard = Some(clip);
                engine.status_message = format!("Copied {:.2}s to audio clipboard (Ctrl+V to paste at playhead)", dur);
            }

            UiCommand::AudioPasteAt { time_sec } => {
                let mut engine = self.engine.lock();
                let Some(cb) = engine.audio_clipboard.clone() else {
                    engine.status_message = "Audio clipboard is empty (select a range & press Ctrl+C)".to_string();
                    return Ok(self.build_state_response());
                };
                let src = engine.source.clone();
                let sr = src.sample_rate.max(8000.0);
                let total = src.len();
                if total < 8 {
                    return Err("No audio loaded".to_string());
                }
                let ins_sec = time_sec.clamp(0.0, src.duration_sec());
                let ins_idx = ((ins_sec * sr as f64).round() as usize).min(total);
                let cb_len = cb.len();
                if cb_len == 0 {
                    return Ok(self.build_state_response());
                }
                engine.push_undo();
                let mut left = Vec::with_capacity(total + cb_len);
                let mut right = Vec::with_capacity(total + cb_len);
                left.extend_from_slice(&src.left[..ins_idx]);
                right.extend_from_slice(&src.right[..ins_idx]);
                let cb_start = left.len();
                left.extend_from_slice(&cb.left[..cb_len]);
                right.extend_from_slice(&cb.right[..cb_len]);
                let cb_end = left.len();
                left.extend_from_slice(&src.left[ins_idx..total]);
                right.extend_from_slice(&src.right[ins_idx..total]);

                let fade = ((0.003 * sr) as usize).min(cb_len / 4);
                for k in 0..fade {
                    let g = k as f32 / fade.max(1) as f32;
                    left[cb_start + k] *= g;
                    right[cb_start + k] *= g;
                    left[cb_end - 1 - k] *= g;
                    right[cb_end - 1 - k] *= g;
                }

                let added_sec = cb_len as f64 / sr as f64;
                for r in &mut engine.snapshot.regions {
                    if r.start_sec >= ins_sec {
                        r.start_sec += added_sec;
                        r.end_sec += added_sec;
                    } else if r.end_sec > ins_sec {
                        r.end_sec += added_sec;
                    }
                }
                let clip = AudioClip {
                    left,
                    right,
                    sample_rate: sr,
                    name: src.name.clone(),
                    capture_origin_samples: src.capture_origin_samples,
                };
                let (b64, cached_path) = persist_clip(&clip);
                engine.source = Arc::new(clip);
                engine.cached_wav_b64 = b64;
                engine.cached_audio_path = cached_path;
                engine.status_message = format!("Pasted {:.2}s at {:.2}s", added_sec, ins_sec);
                engine.sync_to_params(&self.params, true);
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::DragOutSelection { start_sec, end_sec } => {
                let rendered = self.rendered.read().clone();
                let sr = rendered.sample_rate.max(8000.0);
                let total = rendered.len();
                if total < 16 {
                    return Err("No rendered audio available".to_string());
                }
                let s_idx = ((start_sec.min(end_sec).max(0.0) * sr as f64).round() as usize).min(total);
                let e_idx = ((start_sec.max(end_sec) * sr as f64).round() as usize).min(total);
                if e_idx <= s_idx + 16 {
                    return Err("Selection too short to drag out".to_string());
                }
                let base_name = {
                    let engine = self.engine.lock();
                    format!("{}_slice", engine.source.name)
                };
                let sliced = RenderedAudio {
                    left: rendered.left[s_idx..e_idx].to_vec(),
                    right: rendered.right[s_idx..e_idx].to_vec(),
                    sample_rate: sr,
                    generation: rendered.generation,
                    bin_size: PEAK_BIN_SIZE,
                    peaks: Vec::new(),
                    peak_tones: Vec::new(),
                    dry_source: Arc::new(AudioClip::empty(sr)),
                };
                let (path, dropped) = drag_out_rendered_wav(&sliced, &base_name)?;
                let path_str = path.to_string_lossy().to_string();
                let mut engine = self.engine.lock();
                engine.last_export_path = Some(path_str);
                engine.status_message = if dropped {
                    format!("Dropped {:.2}s slice into DAW", (e_idx - s_idx) as f64 / sr as f64)
                } else {
                    "Slice drag cancelled".to_string()
                };
            }

            UiCommand::ToggleLaneMute { lane } => {
                let mut engine = self.engine.lock();
                engine.push_undo();
                if let Some(pos) = engine.snapshot.muted_lanes.iter().position(|&l| l == lane) {
                    engine.snapshot.muted_lanes.remove(pos);
                } else {
                    engine.snapshot.muted_lanes.push(lane);
                }
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::ToggleLaneSolo { lane } => {
                let mut engine = self.engine.lock();
                engine.push_undo();
                if let Some(pos) = engine.snapshot.solo_lanes.iter().position(|&l| l == lane) {
                    engine.snapshot.solo_lanes.remove(pos);
                } else {
                    engine.snapshot.solo_lanes.push(lane);
                }
                needs_render = true;
                needs_persist = true;
            }

            UiCommand::SetGlobalBypass { bypassed } => {
                self.global_bypass.store(bypassed, Ordering::Release);
                let mut engine = self.engine.lock();
                engine.status_message = if bypassed {
                    "Global Bypass ON — listening to raw dry audio (Tab to toggle)".to_string()
                } else {
                    "Global Bypass OFF — listening to processed FX".to_string()
                };
            }

            UiCommand::SetLoop { enabled, start_sec, end_sec } => {
                let sr = self.sample_rate().max(8000.0) as f64;
                let s_idx = (start_sec.min(end_sec).max(0.0) * sr).round() as usize;
                let e_idx = (start_sec.max(end_sec).max(0.0) * sr).round() as usize;
                self.loop_start.store(s_idx, Ordering::Relaxed);
                self.loop_end.store(e_idx, Ordering::Relaxed);
                self.loop_enabled.store(enabled && e_idx > s_idx + 16, Ordering::Release);
                let mut engine = self.engine.lock();
                engine.status_message = if enabled && e_idx > s_idx + 16 {
                    format!("Loop ON ({:.2}s – {:.2}s)", start_sec.min(end_sec), start_sec.max(end_sec))
                } else {
                    "Loop OFF".to_string()
                };
            }

            UiCommand::ExportWav => {
                let rendered = self.rendered.read().clone();
                let base_name = {
                    let engine = self.engine.lock();
                    engine.source.name.clone()
                };
                let path = export_rendered_wav(&rendered, &base_name)?;
                let path_str = path.to_string_lossy().to_string();
                {
                    let mut engine = self.engine.lock();
                    engine.last_export_path = Some(path_str);
                    engine.status_message = format!(
                        "Exported {}",
                        path.file_name()
                            .and_then(|f| f.to_str())
                            .unwrap_or("render.wav")
                    );
                }
            }

            UiCommand::DragOutWav => {
                let rendered = self.rendered.read().clone();
                let base_name = {
                    let engine = self.engine.lock();
                    engine.source.name.clone()
                };
                let (path, dropped) = drag_out_rendered_wav(&rendered, &base_name)?;
                let path_str = path.to_string_lossy().to_string();
                {
                    let mut engine = self.engine.lock();
                    engine.last_export_path = Some(path_str);
                    engine.status_message = if dropped {
                        format!(
                            "Dropped {} into DAW",
                            path.file_name()
                                .and_then(|f| f.to_str())
                                .unwrap_or("render.wav")
                        )
                    } else {
                        "Drag cancelled".to_string()
                    };
                }
            }

            UiCommand::UpdateRegionEnvelope { id, gain_db, fade_in_frac, fade_out_frac, push_undo } => {
                let mut engine = self.engine.lock();
                if push_undo { engine.push_undo(); }
                if let Some(region) = engine.snapshot.regions.iter_mut().find(|r| r.id == id) {
                    region.gain_db = if gain_db.is_finite() { gain_db.clamp(-24.0, 12.0) } else { 0.0 };
                    region.fade_in_frac = if fade_in_frac.is_finite() { fade_in_frac.clamp(0.0, 0.5) } else { 0.0 };
                    region.fade_out_frac = if fade_out_frac.is_finite() { fade_out_frac.clamp(0.0, 0.5) } else { 0.0 };
                    needs_render = true;
                    needs_persist = true;
                }
            }

            UiCommand::SetBeatParams { gain, muted } => {
                let clean_gain = if gain.is_finite() { gain.clamp(0.0, 1.5) } else { 0.70 };
                self.beat_gain_bits.store(clean_gain.to_bits(), Ordering::Relaxed);
                self.beat_muted.store(muted, Ordering::Release);
                let mut engine = self.engine.lock();
                engine.beat_gain = clean_gain;
                engine.beat_muted = muted;
            }

            UiCommand::ClearBeat => {
                let sr = self.sample_rate();
                let empty = Arc::new(AudioClip::empty(sr));
                { *self.beat_clip.write() = empty.clone(); }
                { self.beat_peaks.write().clear(); }
                let next_gen = self.beat_gen.load(Ordering::Relaxed) + 1;
                self.beat_gen.store(next_gen, Ordering::Release);
                let mut engine = self.engine.lock();
                engine.beat = empty;
                engine.beat_muted = false;
                engine.status_message = "Removed reference beat track".to_string();
            }

            UiCommand::SavePreset { name, effect, params } => {
                let clean_name = name.trim().chars().take(36).collect::<String>();
                if clean_name.is_empty() { return Err("Preset name cannot be empty".to_string()); }
                let clean_params = params.clamped(effect);
                let mut engine = self.engine.lock();
                if let Some(existing) = engine.presets.iter_mut().find(|p| !p.factory && p.effect == effect && p.name.eq_ignore_ascii_case(&clean_name)) {
                    existing.params = clean_params;
                } else {
                    engine.presets.push(EffectPreset { name: clean_name.clone(), effect, params: clean_params, factory: false });
                }
                save_user_presets(&engine.presets);
                engine.status_message = format!("Saved preset \"{clean_name}\" ({})", effect.name());
            }

            UiCommand::DeletePreset { name, effect } => {
                let clean_name = name.trim();
                let mut engine = self.engine.lock();
                let before = engine.presets.len();
                engine.presets.retain(|p| p.factory || p.effect != effect || !p.name.eq_ignore_ascii_case(clean_name));
                if engine.presets.len() != before {
                    save_user_presets(&engine.presets);
                    engine.status_message = format!("Deleted preset \"{clean_name}\"");
                }
            }

            UiCommand::ExportStems => {
                let (source, regions, bpm, base_name) = {
                    let mut engine = self.engine.lock();
                    if engine.source.is_empty() {
                        return Err("Load or capture audio before exporting stems".to_string());
                    }
                    engine.status_message = "Rendering aligned stems...".to_string();
                    let active_regs = filter_lane_regions(&engine.snapshot.regions, &engine.snapshot.muted_lanes, &engine.snapshot.solo_lanes);
                    (engine.source.clone(), active_regs, engine.snapshot.bpm, engine.source.name.clone())
                };
                let weak = Arc::downgrade(self);
                let _ = thread::Builder::new()
                    .name("vantal-export-stems".to_string())
                    .spawn(move || {
                        let stems = render_effect_stems(&source, &regions, bpm);
                        let res = export_stems_folder(&stems, &base_name);
                        if let Some(shared) = weak.upgrade() {
                            let mut engine = shared.engine.lock();
                            match res {
                                Ok((folder, count)) => {
                                    engine.last_export_path = Some(folder.to_string_lossy().to_string());
                                    engine.status_message = format!("Exported {count} aligned stems");
                                }
                                Err(err) => {
                                    engine.status_message = format!("Stem export error: {err}");
                                }
                            }
                        }
                    });
            }

            UiCommand::DragOutStems => {
                let (source, regions, bpm, base_name) = {
                    let engine = self.engine.lock();
                    let active_regs = filter_lane_regions(&engine.snapshot.regions, &engine.snapshot.muted_lanes, &engine.snapshot.solo_lanes);
                    (engine.source.clone(), active_regs, engine.snapshot.bpm, engine.source.name.clone())
                };
                if source.is_empty() { return Err("Load or capture audio before dragging stems".to_string()); }
                let stems = render_effect_stems(&source, &regions, bpm);
                let (folder, count, dropped) = drag_out_stems(&stems, &base_name)?;
                let mut engine = self.engine.lock();
                engine.last_export_path = Some(folder.to_string_lossy().to_string());
                engine.status_message = if dropped { format!("Dropped {count} stems into DAW") } else { format!("Exported {count} stems (drag cancelled)") };
            }
        }

        if needs_persist {
            let engine = self.engine.lock();
            engine.sync_to_params(&self.params, false);
        }
        if needs_render {
            self.request_render();
        }

        Ok(self.build_state_response())
    }

    pub fn build_state_response(&self) -> StateResponse {
        self.hydrate_from_params_if_needed();

        let rendered = self.rendered.read().clone();
        let engine = self.engine.lock();

        let sr = if rendered.len() > 0 {
            rendered.sample_rate
        } else if !engine.source.is_empty() {
            engine.source.sample_rate
        } else {
            self.sample_rate()
        };

        let is_capturing = self.is_capturing.load(Ordering::Acquire);
        let is_capture_armed =
            is_capturing && !self.capture_recording_active.load(Ordering::Acquire);
        let capture_sec = if is_capturing && !is_capture_armed {
            self.captured_samples.load(Ordering::Relaxed) as f64 / sr.max(8000.0) as f64
        } else {
            0.0
        };

        let playhead_samples = self.playhead_samples.load(Ordering::Relaxed);
        let playhead_sec = playhead_samples as f64 / sr.max(8000.0) as f64;

        let playing = match engine.mode {
            PlaybackMode::Solo => self.solo_playing.load(Ordering::Relaxed),
            PlaybackMode::WithSong => {
                self.host_playing.load(Ordering::Relaxed)
                    || self.solo_playing.load(Ordering::Relaxed)
            }
        };

        StateResponse {
            regions: engine.snapshot.regions.clone(),
            selected_region_id: engine.selected_region_id,
            active_brush: engine.active_brush,
            brush_defaults: engine.brush_defaults.clone(),
            bpm: engine.snapshot.bpm,
            snap: engine.snapshot.snap,
            mode: engine.mode,
            playing,
            auditioning: self.audition_active.load(Ordering::Relaxed),
            is_capturing,
            is_capture_armed,
            capture_sec,
            is_rendering: self.is_rendering.load(Ordering::Acquire),
            rendered_gen: self.rendered_gen.load(Ordering::Acquire),
            playhead_sec,
            duration_sec: rendered.duration_sec().max(engine.source.duration_sec()),
            source_duration_sec: engine.source.duration_sec(),
            sample_rate: sr,
            audio_name: engine.source.name.clone(),
            has_audio: !engine.source.is_empty(),
            can_undo: !engine.undo_stack.is_empty(),
            can_redo: !engine.redo_stack.is_empty(),
            lane_count: engine.lane_count.max(1),
            muted_lanes: engine.snapshot.muted_lanes.clone(),
            solo_lanes: engine.snapshot.solo_lanes.clone(),
            global_bypass: self.global_bypass.load(Ordering::Acquire),
            loop_enabled: self.loop_enabled.load(Ordering::Acquire),
            loop_start_sec: self.loop_start.load(Ordering::Relaxed) as f64 / sr.max(8000.0) as f64,
            loop_end_sec: self.loop_end.load(Ordering::Relaxed) as f64 / sr.max(8000.0) as f64,
            has_audio_clipboard: engine.audio_clipboard.is_some(),
            has_beat: !engine.beat.is_empty(),
            beat_name: engine.beat.name.clone(),
            beat_duration_sec: engine.beat.duration_sec(),
            beat_gain: engine.beat_gain,
            beat_muted: engine.beat_muted,
            beat_gen: self.beat_gen.load(Ordering::Acquire),
            presets: engine.presets.clone(),
            status_message: engine.status_message.clone(),
            last_export_path: engine.last_export_path.clone(),
        }
    }

    pub fn build_peaks_response(&self) -> PeaksResponse {
        self.hydrate_from_params_if_needed();
        let rendered = self.rendered.read().clone();
        PeaksResponse {
            generation: rendered.generation,
            bin_size: rendered.bin_size,
            sample_rate: rendered.sample_rate,
            total_samples: rendered.len(),
            duration_sec: rendered.duration_sec(),
            peaks: rendered.peaks.clone(),
            peak_tones: rendered.peak_tones.clone(),
        }
    }

    pub fn build_beat_peaks_response(&self) -> PeaksResponse {
        let beat = self.beat_clip.read().clone();
        let peaks = self.beat_peaks.read().clone();
        PeaksResponse {
            generation: self.beat_gen.load(Ordering::Acquire),
            bin_size: self.beat_peaks_bin_size.load(Ordering::Relaxed),
            sample_rate: beat.sample_rate,
            total_samples: beat.len(),
            duration_sec: beat.duration_sec(),
            peaks,
            peak_tones: Vec::new(),
        }
    }
}

pub fn compute_peaks(left: &[f32], right: &[f32], bin_size: usize) -> Vec<f32> {
    let n = left.len().min(right.len());
    if n == 0 || bin_size == 0 {
        return Vec::new();
    }
    let num_bins = (n + bin_size - 1) / bin_size;
    let mut peaks = Vec::with_capacity(num_bins * 2);

    for bin in 0..num_bins {
        let start = bin * bin_size;
        let end = (start + bin_size).min(n);
        let mut min_v = 0.0_f32;
        let mut max_v = 0.0_f32;
        for i in start..end {
            let l = left[i];
            let r = right[i];
            if l < min_v {
                min_v = l;
            }
            if r < min_v {
                min_v = r;
            }
            if l > max_v {
                max_v = l;
            }
            if r > max_v {
                max_v = r;
            }
        }
        peaks.push((min_v * 1000.0).round() * 0.001);
        peaks.push((max_v * 1000.0).round() * 0.001);
    }
    peaks
}

fn filter_lane_regions(
    regions: &[EffectRegion],
    muted_lanes: &[usize],
    solo_lanes: &[usize],
) -> Vec<EffectRegion> {
    let has_solo = !solo_lanes.is_empty();
    regions
        .iter()
        .filter(|r| {
            if has_solo {
                solo_lanes.contains(&r.lane)
            } else {
                !muted_lanes.contains(&r.lane)
            }
        })
        .cloned()
        .collect()
}

pub fn compute_peak_tones(left: &[f32], right: &[f32], bin_size: usize) -> Vec<f32> {
    let n = left.len().min(right.len());
    if n == 0 || bin_size == 0 {
        return Vec::new();
    }
    let num_bins = (n + bin_size - 1) / bin_size;
    let mut tones = Vec::with_capacity(num_bins);
    for bin in 0..num_bins {
        let start = bin * bin_size;
        let end = (start + bin_size).min(n);
        let mut mag = 0.0_f32;
        let mut diff = 0.0_f32;
        let mut prev = 0.5 * (left[start] + right[start]);
        for i in start..end {
            let m = 0.5 * (left[i] + right[i]);
            mag += m.abs();
            diff += (m - prev).abs();
            prev = m;
        }
        // High-frequency activity ratio mapped to 0.0 (bass) .. 1.0 (treble/sibilance)
        let ratio = if mag > 1e-6 { (diff / mag) * 0.95 } else { 0.45 };
        tones.push((ratio.clamp(0.0, 1.0) * 100.0).round() * 0.01);
    }
    tones
}

pub struct RenderWorker;

impl RenderWorker {
    pub fn spawn(
        weak_shared: Weak<SharedState>,
        render_rx: Receiver<()>,
        garbage_rx: Receiver<Arc<RenderedAudio>>,
        beat_garbage_rx: Receiver<Arc<AudioClip>>,
    ) {
        let _ = thread::Builder::new()
            .name("vantal-render-worker".to_string())
            .spawn(move || {
                prune_old_cache_files(30);
                loop {
                while garbage_rx.try_recv().is_ok() {}
                while beat_garbage_rx.try_recv().is_ok() {}

                match render_rx.recv_timeout(Duration::from_millis(50)) {
                    Ok(()) => {
                        let deadline = Instant::now() + Duration::from_millis(RENDER_DEBOUNCE_MS);
                        loop {
                            let rem = deadline.saturating_duration_since(Instant::now());
                            if rem.is_zero() {
                                break;
                            }
                            match render_rx.recv_timeout(rem) {
                                Ok(()) => continue,
                                Err(RecvTimeoutError::Timeout) => break,
                                Err(RecvTimeoutError::Disconnected) => return,
                            }
                        }

                        let Some(shared) = weak_shared.upgrade() else {
                            return;
                        };

                        let (source, regions, bpm, muted_lanes, solo_lanes) = {
                            let engine = shared.engine.lock();
                            (
                                engine.source.clone(),
                                engine.snapshot.regions.clone(),
                                engine.snapshot.bpm,
                                engine.snapshot.muted_lanes.clone(),
                                engine.snapshot.solo_lanes.clone(),
                            )
                        };

                        let active_regions = filter_lane_regions(&regions, &muted_lanes, &solo_lanes);
                        let rendered_bufs = render_timeline(&source, &active_regions, bpm);
                        let buf_len = rendered_bufs.left.len().min(rendered_bufs.right.len());
                        let bin_size = (buf_len / 16_384).max(PEAK_BIN_SIZE);
                        let peaks = compute_peaks(
                            &rendered_bufs.left,
                            &rendered_bufs.right,
                            bin_size,
                        );
                        let peak_tones = compute_peak_tones(
                            &rendered_bufs.left,
                            &rendered_bufs.right,
                            bin_size,
                        );
                        let next_gen = shared.rendered_gen.load(Ordering::Relaxed) + 1;

                        let new_audio = Arc::new(RenderedAudio {
                            left: rendered_bufs.left,
                            right: rendered_bufs.right,
                            sample_rate: rendered_bufs.sample_rate,
                            generation: next_gen,
                            bin_size,
                            peaks,
                            peak_tones,
                            dry_source: source,
                        });

                        {
                            let mut w = shared.rendered.write();
                            *w = new_audio;
                        }
                        shared.rendered_gen.store(next_gen, Ordering::Release);
                        if render_rx.is_empty() {
                            shared.is_rendering.store(false, Ordering::Release);
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        if weak_shared.strong_count() == 0 {
                            return;
                        }
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            });
    }
}
