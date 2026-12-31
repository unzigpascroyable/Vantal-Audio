pub mod dsp;
pub mod editor;
pub mod model;
pub mod platform;
pub mod state;

use std::sync::atomic::Ordering;
use std::sync::Arc;

use nih_plug::prelude::*;

use crate::dsp::worker::{SharedState, MODE_WITH_SONG};
use crate::editor::VantalEditor;
use crate::dsp::utils::soft_clip;
use crate::state::{AudioClip, CaptureChunk, RenderedAudio, VantalParams, CAPTURE_CHUNK_CAP};

pub struct Vantal {
    params: Arc<VantalParams>,
    shared: Arc<SharedState>,

    active_render: Option<Arc<RenderedAudio>>,
    active_render_gen: u64,
    active_beat: Option<Arc<AudioClip>>,
    active_beat_gen: u64,
    playhead_pos: usize,
    audition_pos: usize,
    was_auditioning: bool,
    capture_stop_grace_samples: usize,
}

impl Default for Vantal {
    fn default() -> Self {
        let params = Arc::new(VantalParams::default());
        let shared = SharedState::new(params.clone());
        Self {
            params,
            shared,
            active_render: None,
            active_render_gen: 0,
            active_beat: None,
            active_beat_gen: 0,
            playhead_pos: 0,
            audition_pos: 0,
            was_auditioning: false,
            capture_stop_grace_samples: 0,
        }
    }
}

impl Vantal {
    #[inline]
    fn poll_rendered_audio(&mut self) {
        let latest_gen = self.shared.rendered_gen.load(Ordering::Acquire);
        if latest_gen != self.active_render_gen {
            if let Some(guard) = self.shared.rendered.try_read() {
                let next_arc = guard.clone();
                let new_gen = next_arc.generation;
                drop(guard);

                if let Some(old_arc) = self.active_render.replace(next_arc) {
                    let _ = self.shared.garbage_tx.try_send(old_arc);
                }
                self.active_render_gen = new_gen;
            }
        }
        let latest_beat_gen = self.shared.beat_gen.load(Ordering::Acquire);
        if latest_beat_gen != self.active_beat_gen {
            if let Some(guard) = self.shared.beat_clip.try_read() {
                let next_beat = guard.clone();
                drop(guard);
                if let Some(old_beat) = self.active_beat.replace(next_beat) {
                    let _ = self.shared.beat_garbage_tx.try_send(old_beat);
                }
                self.active_beat_gen = latest_beat_gen;
            }
        }
    }

    #[inline]
    fn capture_input(&self, channels: &[&mut [f32]], num_samples: usize) {
        if !self.shared.is_capturing.load(Ordering::Acquire) {
            return;
        }
        let Some(guard) = self.shared.capture_tx.try_lock() else {
            return;
        };
        let Some(tx) = guard.as_ref() else {
            return;
        };

        let is_stereo = channels.len() >= 2;
        let mut offset = 0usize;
        while offset < num_samples {
            let count = (num_samples - offset).min(CAPTURE_CHUNK_CAP);
            let mut chunk = CaptureChunk::empty();
            chunk.len = count;
            if is_stereo {
                chunk.left[..count].copy_from_slice(&channels[0][offset..offset + count]);
                chunk.right[..count].copy_from_slice(&channels[1][offset..offset + count]);
            } else if !channels.is_empty() {
                chunk.left[..count].copy_from_slice(&channels[0][offset..offset + count]);
                chunk.right[..count].copy_from_slice(&channels[0][offset..offset + count]);
            }
            if tx.try_send(chunk).is_err() {
                break;
            }
            offset += count;
        }
    }
}

impl Plugin for Vantal {
    const NAME: &'static str = "Vantal";
    const VENDOR: &'static str = "Vantal Audio";
    const URL: &'static str = "https://vantal.audio";
    const EMAIL: &'static str = "hello@vantal.audio";
    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(2),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(2),
            ..AudioIOLayout::const_default()
        },
        AudioIOLayout {
            main_input_channels: NonZeroU32::new(1),
            main_output_channels: NonZeroU32::new(1),
            ..AudioIOLayout::const_default()
        },
    ];

    const MIDI_INPUT: MidiConfig = MidiConfig::None;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        self.shared.hydrate_from_params_if_needed();
        Some(Box::new(VantalEditor::new(self.shared.clone())))
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.shared.set_host_sample_rate(buffer_config.sample_rate);
        self.shared.hydrate_from_params_if_needed();
        self.playhead_pos = 0;
        self.audition_pos = 0;
        self.was_auditioning = false;
        self.capture_stop_grace_samples = 0;
        true
    }

    fn reset(&mut self) {
        self.playhead_pos = 0;
        self.audition_pos = 0;
        self.was_auditioning = false;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let num_samples = buffer.samples();
        if num_samples == 0 {
            return ProcessStatus::Normal;
        }

        let transport = context.transport();
        self.shared
            .host_playing
            .store(transport.playing, Ordering::Relaxed);
        if let Some(pos) = transport.pos_samples() {
            self.shared.host_pos_samples.store(pos, Ordering::Relaxed);
        }
        if let Some(bpm) = transport.tempo {
            if bpm.is_finite() && (40.0..=240.0).contains(&bpm) {
                self.shared
                    .host_bpm_bits
                    .store(bpm.to_bits(), Ordering::Relaxed);
            }
        }

        self.poll_rendered_audio();

        let seek = self.shared.seek_request.swap(-1, Ordering::Relaxed);
        if seek >= 0 {
            self.playhead_pos = seek as usize;
        }

        let channels = buffer.as_slice();
        let num_channels = channels.len();

        if self.shared.is_capturing.load(Ordering::Acquire) {
            if !self.shared.capture_auto_stop.load(Ordering::Acquire) {
                let mut recording = self.shared.capture_recording_active.load(Ordering::Acquire);

                if !recording {
                    if transport.playing {
                        // Lock exact sample origin the instant DAW starts playing the Playlist
                        let origin = transport.pos_samples().unwrap_or(0).max(0);
                        self.shared
                            .capture_origin_samples
                            .store(origin, Ordering::Relaxed);
                        self.shared
                            .capture_synced_to_host
                            .store(true, Ordering::Release);
                        self.shared
                            .capture_recording_active
                            .store(true, Ordering::Release);
                        self.capture_stop_grace_samples = 0;
                        recording = true;
                    } else if block_has_signal(channels, num_samples) {
                        // Standalone or live mic input while DAW transport is stopped
                        self.shared
                            .capture_origin_samples
                            .store(0, Ordering::Relaxed);
                        self.shared
                            .capture_synced_to_host
                            .store(false, Ordering::Release);
                        self.shared
                            .capture_recording_active
                            .store(true, Ordering::Release);
                        self.capture_stop_grace_samples = 0;
                        recording = true;
                    }
                } else if self.shared.capture_synced_to_host.load(Ordering::Acquire) {
                    if transport.playing {
                        self.capture_stop_grace_samples = 0;
                    } else {
                        // Auto-finalize cleanly after ~150 ms of sustained DAW stop
                        self.capture_stop_grace_samples += num_samples;
                        let grace_limit = (self.shared.sample_rate() * 0.15) as usize;
                        if self.capture_stop_grace_samples >= grace_limit {
                            self.shared.capture_auto_stop.store(true, Ordering::Release);
                            recording = false;
                        }
                    }
                }

                if recording {
                    self.capture_input(channels, num_samples);
                }
            }
            // KeepAlive prevents FL Studio Smart Disable from suspending capture during silent gaps
            return ProcessStatus::KeepAlive;
        } else {
            self.capture_stop_grace_samples = 0;
        }

        let Some(rendered) = self.active_render.as_ref() else {
            return ProcessStatus::Normal;
        };
        let total_len = rendered.len();
        if total_len == 0 {
            return ProcessStatus::Normal;
        }

        if self.shared.audition_active.load(Ordering::Acquire) {
            let start = self
                .shared
                .audition_start
                .load(Ordering::Relaxed)
                .min(total_len.saturating_sub(1));
            let end = self
                .shared
                .audition_end
                .load(Ordering::Relaxed)
                .clamp(start + 1, total_len);

            if !self.was_auditioning || self.audition_pos < start || self.audition_pos >= end {
                self.audition_pos = start;
                self.was_auditioning = true;
            }

            let beat_gain = if self.shared.beat_muted.load(Ordering::Acquire) { 0.0 } else { f32::from_bits(self.shared.beat_gain_bits.load(Ordering::Relaxed)).clamp(0.0, 1.5) };
            let beat_ref = if beat_gain > 0.001 { self.active_beat.as_deref().filter(|b| !b.is_empty()) } else { None };
            for i in 0..num_samples {
                if self.audition_pos < end {
                    let mut l = rendered.left[self.audition_pos];
                    let mut r = rendered.right[self.audition_pos];
                    if let Some(beat) = beat_ref {
                        if self.audition_pos < beat.len() {
                            l = soft_clip(l + beat.left[self.audition_pos] * beat_gain);
                            r = soft_clip(r + beat.right[self.audition_pos] * beat_gain);
                        }
                    }
                    write_frame(channels, num_channels, i, l, r);
                    self.audition_pos += 1;
                } else {
                    write_frame(channels, num_channels, i, 0.0, 0.0);
                }
            }

            self.shared.playhead_samples.store(
                self.audition_pos.min(total_len.saturating_sub(1)),
                Ordering::Relaxed,
            );

            if self.audition_pos >= end {
                self.shared.audition_active.store(false, Ordering::Release);
                self.was_auditioning = false;
            }
            return ProcessStatus::KeepAlive;
        } else {
            self.was_auditioning = false;
        }

        let mode = self.shared.playback_mode.load(Ordering::Relaxed);
        let solo_playing = self.shared.solo_playing.load(Ordering::Relaxed);

        if mode == MODE_WITH_SONG && transport.playing {
            let origin = self.shared.capture_origin_samples.load(Ordering::Relaxed);
            let host_pos = transport.pos_samples().unwrap_or(self.playhead_pos as i64);
            let mut rel = host_pos - origin;

            for i in 0..num_samples {
                if rel >= 0 && (rel as usize) < total_len {
                    let idx = rel as usize;
                    write_frame(
                        channels,
                        num_channels,
                        i,
                        rendered.left[idx],
                        rendered.right[idx],
                    );
                }
                rel += 1;
            }

            if rel >= 0 {
                self.shared.playhead_samples.store(
                    (rel as usize).min(total_len.saturating_sub(1)),
                    Ordering::Relaxed,
                );
            }
            return ProcessStatus::KeepAlive;
        }

        if solo_playing {
            if self.playhead_pos >= total_len {
                self.playhead_pos = 0;
            }

            let beat_gain = if self.shared.beat_muted.load(Ordering::Acquire) { 0.0 } else { f32::from_bits(self.shared.beat_gain_bits.load(Ordering::Relaxed)).clamp(0.0, 1.5) };
            let beat_ref = if beat_gain > 0.001 { self.active_beat.as_deref().filter(|b| !b.is_empty()) } else { None };
            for i in 0..num_samples {
                let mut l = rendered.left[self.playhead_pos];
                let mut r = rendered.right[self.playhead_pos];
                if let Some(beat) = beat_ref {
                    if self.playhead_pos < beat.len() {
                        l = soft_clip(l + beat.left[self.playhead_pos] * beat_gain);
                        r = soft_clip(r + beat.right[self.playhead_pos] * beat_gain);
                    }
                }
                write_frame(channels, num_channels, i, l, r);
                self.playhead_pos += 1;
                if self.playhead_pos >= total_len {
                    self.playhead_pos = 0;
                }
            }

            self.shared
                .playhead_samples
                .store(self.playhead_pos, Ordering::Relaxed);
            return ProcessStatus::KeepAlive;
        }

        if mode == MODE_WITH_SONG {
            ProcessStatus::KeepAlive
        } else {
            ProcessStatus::Normal
        }
    }
}

#[inline]
fn write_frame(
    channels: &mut [&mut [f32]],
    num_channels: usize,
    sample_idx: usize,
    l: f32,
    r: f32,
) {
    if num_channels >= 2 {
        channels[0][sample_idx] = l;
        channels[1][sample_idx] = r;
    } else if num_channels == 1 {
        channels[0][sample_idx] = 0.5 * (l + r);
    }
}

#[inline]
fn block_has_signal(channels: &[&mut [f32]], num_samples: usize) -> bool {
    const THRESHOLD: f32 = 0.0005; // ~ -66 dBFS
    for ch in channels.iter().take(2) {
        for &s in ch.iter().take(num_samples) {
            if s.abs() > THRESHOLD {
                return true;
            }
        }
    }
    false
}

impl ClapPlugin for Vantal {
    const CLAP_ID: &'static str = "audio.vantal.vantal";
    const CLAP_DESCRIPTION: Option<&'static str> =
        Some("Paintable vocal & audio effect canvas plugin");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Stereo,
        ClapFeature::Mono,
        ClapFeature::Glitch,
        ClapFeature::MultiEffects,
    ];
}

impl Vst3Plugin for Vantal {
    const VST3_CLASS_ID: [u8; 16] = *b"VantalAudioFx001";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] = &[
        Vst3SubCategory::Fx,
        Vst3SubCategory::Tools,
        Vst3SubCategory::Distortion,
        Vst3SubCategory::Delay,
    ];
}

nih_export_clap!(Vantal);
nih_export_vst3!(Vantal);
