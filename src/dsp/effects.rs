use std::f32::consts::{PI, SQRT_2, TAU};

use crate::dsp::utils::{
    cepstral_formant_shift, crossfade_gain, detect_pitch_hz, diatonic_voice_intervals,
    fft_in_place, ola_pitch_shift, read_interpolated, soft_clip, Biquad, FastRng,
    FractionalDelay, OnePole, StereoReverb,
};
use crate::model::{DirtType, EffectParams, EffectRegion, EffectType};
use crate::state::AudioClip;

pub struct RenderedBuffers {
    pub left: Vec<f32>,
    pub right: Vec<f32>,
    pub sample_rate: f32,
}

struct RegionWetResult {
    wet_l: Vec<f32>,
    wet_r: Vec<f32>,
    tail_l: Vec<f32>,
    tail_r: Vec<f32>,
    additive_in_region: bool,
}

pub fn render_timeline(
    source: &AudioClip,
    regions: &[EffectRegion],
    bpm: f64,
) -> RenderedBuffers {
    render_timeline_internal(source, regions, bpm, true)
}

fn render_timeline_internal(
    source: &AudioClip,
    regions: &[EffectRegion],
    bpm: f64,
    apply_clip: bool,
) -> RenderedBuffers {
    let sr = source.sample_rate.max(8000.0);
    let src_len = source.len();
    if src_len == 0 {
        return RenderedBuffers {
            left: Vec::new(),
            right: Vec::new(),
            sample_rate: sr,
        };
    }

    let safe_bpm = bpm.clamp(40.0, 240.0);

    let mut active: Vec<&EffectRegion> = regions.iter().filter(|r| !r.bypassed).collect();
    active.sort_by(|a, b| {
        a.start_sec
            .total_cmp(&b.start_sec)
            .then_with(|| a.lane.cmp(&b.lane))
            .then_with(|| a.id.cmp(&b.id))
    });

    let mut total_len = src_len;
    for r in &active {
        let end_s = ((r.end_sec.max(0.0) * sr as f64).round() as usize).min(src_len);
        let tail_sec = estimate_tail_secs(r, safe_bpm);
        if tail_sec > 0.0 {
            let tail_samples = (tail_sec * sr as f64).round() as usize;
            total_len = total_len.max(end_s + tail_samples);
        }
    }
    let max_total = src_len + (sr * 6.0) as usize;
    total_len = total_len.min(max_total);

    let mut out_l = vec![0.0_f32; total_len];
    let mut out_r = vec![0.0_f32; total_len];
    let mut touched = vec![false; total_len];
    out_l[..src_len].copy_from_slice(&source.left[..src_len]);
    out_r[..src_len].copy_from_slice(&source.right[..src_len]);

    let fade_default = ((0.008 * sr) as usize).max(16);

    for region in active {
        let start = ((region.start_sec.max(0.0) * sr as f64).round() as usize).min(src_len);
        let end = ((region.end_sec.max(0.0) * sr as f64).round() as usize).min(src_len);
        if end <= start + 8 {
            continue;
        }

        let params = region.params.clone().clamped(region.effect);
        let reg_gain_db = if region.gain_db.is_finite() {
            region.gain_db.clamp(-24.0, 12.0)
        } else {
            0.0
        };
        let reg_gain = 10.0_f32.powf(reg_gain_db / 20.0);
        let fade_in_frac = if region.fade_in_frac.is_finite() {
            region.fade_in_frac.clamp(0.0, 0.5)
        } else {
            0.0
        };
        let fade_out_frac = if region.fade_out_frac.is_finite() {
            region.fade_out_frac.clamp(0.0, 0.5)
        } else {
            0.0
        };

        if region.effect == EffectType::Stutter && params.stutter_lead_in {
            apply_stutter_lead_in(
                &mut out_l,
                &mut out_r,
                &mut touched,
                start,
                end,
                sr,
                safe_bpm,
                &params,
                reg_gain,
            );
            continue;
        }

        if region.effect == EffectType::BackVerb {
            apply_back_verb(
                &mut out_l,
                &mut out_r,
                &mut touched,
                start,
                end,
                sr,
                &params,
                reg_gain,
            );
            continue;
        }

        if region.effect == EffectType::Riser && params.riser_lead_in {
            apply_riser_lead_in(
                &mut out_l,
                &mut out_r,
                &mut touched,
                start,
                end,
                sr,
                &params,
                reg_gain,
            );
            continue;
        }

        let slice_l = &out_l[start..end];
        let slice_r = &out_r[start..end];
        let slice_len = end - start;

        let res = match region.effect {
            EffectType::Stutter => render_stutter(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::Throw => render_throw(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::Deep => render_pitch_effect(slice_l, slice_r, sr, &params, false),
            EffectType::High => render_pitch_effect(slice_l, slice_r, sr, &params, true),
            EffectType::Chop => render_chop(slice_l, slice_r, sr, safe_bpm, start, &params),
            EffectType::Dirt => render_dirt(slice_l, slice_r, sr, &params),
            EffectType::Phone => render_phone(slice_l, slice_r, sr, region.id, &params),
            EffectType::Doubler => render_doubler(slice_l, slice_r, sr, &params),
            EffectType::TapeStop => render_tape_stop(slice_l, slice_r, sr, &params),
            EffectType::Reverse => render_reverse(slice_l, slice_r, sr, &params),
            EffectType::BackVerb => unreachable!(),
            EffectType::Underwater => render_underwater(slice_l, slice_r, sr, &params),
            EffectType::Halftime => render_halftime(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::TapeStart => render_tape_start(slice_l, slice_r, sr, &params),
            EffectType::Harmonies => render_harmonies(slice_l, slice_r, sr, &params),
            EffectType::Glitch => render_glitch_v1(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::Formant => render_formant(slice_l, slice_r, sr, &params),
            EffectType::Shimmer => render_shimmer(slice_l, slice_r, sr, &params),
            EffectType::Freeze => render_freeze(slice_l, slice_r, sr, region.id, &params),
            EffectType::Riser => render_riser(slice_l, slice_r, sr, &params),
            EffectType::Spinback => render_spinback(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::Granular => render_granular(slice_l, slice_r, sr, region.id, &params),
            EffectType::Orbit => render_orbit(slice_l, slice_r, sr, safe_bpm, start, &params),
            EffectType::Flanger => render_flanger(slice_l, slice_r, sr, safe_bpm, start, &params),
            EffectType::Delay => render_delay(slice_l, slice_r, sr, safe_bpm, &params),
            EffectType::Chorus => render_chorus(slice_l, slice_r, sr, safe_bpm, start, &params),
            EffectType::Tremolo => render_tremolo(slice_l, slice_r, sr, safe_bpm, start, &params),
        };

        let mix = params.mix.clamp(0.0, 1.0);
        let min_fade = fade_default.min(slice_len / 4).max(4);
        let custom_fi = ((fade_in_frac * slice_len as f32).round() as usize).max(min_fade);
        let custom_fo = ((fade_out_frac * slice_len as f32).round() as usize).max(min_fade);
        let has_custom_vol =
            (reg_gain_db.abs() > 0.05) || fade_in_frac > 0.005 || fade_out_frac > 0.005;

        for i in 0..slice_len {
            let env = asym_slice_env(i, slice_len, custom_fi, custom_fo);
            let m = mix * env;
            let dry_l = out_l[start + i];
            let dry_r = out_r[start + i];
            if res.additive_in_region {
                out_l[start + i] = dry_l + res.wet_l[i] * m * reg_gain;
                out_r[start + i] = dry_r + res.wet_r[i] * m * reg_gain;
            } else if has_custom_vol {
                let base_env = crossfade_gain(i, slice_len, min_fade);
                let vol_curve = 1.0 + (reg_gain * env - 1.0) * base_env;
                let wet_mix = mix * base_env;
                let sig_l = dry_l * (1.0 - wet_mix) + res.wet_l[i] * wet_mix;
                let sig_r = dry_r * (1.0 - wet_mix) + res.wet_r[i] * wet_mix;
                out_l[start + i] = sig_l * vol_curve;
                out_r[start + i] = sig_r * vol_curve;
            } else {
                out_l[start + i] = dry_l * (1.0 - m) + res.wet_l[i] * m;
                out_r[start + i] = dry_r * (1.0 - m) + res.wet_r[i] * m;
            }
            touched[start + i] = true;
        }

        if !res.tail_l.is_empty() && end < total_len {
            let tail_avail = (total_len - end).min(res.tail_l.len());
            let tail_fade_out = ((0.03 * sr) as usize).min(tail_avail / 2).max(1);
            for i in 0..tail_avail {
                let end_fade = if i + tail_fade_out >= tail_avail {
                    let rem = tail_avail - 1 - i;
                    rem as f32 / tail_fade_out as f32
                } else {
                    1.0
                };
                out_l[end + i] += res.tail_l[i] * mix * reg_gain * end_fade;
                out_r[end + i] += res.tail_r[i] * mix * reg_gain * end_fade;
                touched[end + i] = true;
            }
        }
    }

    if apply_clip {
        for i in 0..total_len {
            if touched[i] {
                out_l[i] = soft_clip(out_l[i]);
                out_r[i] = soft_clip(out_r[i]);
            }
        }
    }

    RenderedBuffers {
        left: out_l,
        right: out_r,
        sample_rate: sr,
    }
}

pub fn estimate_tail_secs(region: &EffectRegion, bpm: f64) -> f64 {
    let p = &region.params;
    match region.effect {
        EffectType::Throw => {
            let delay_s = p.rate.duration_secs(bpm);
            let fb = p.feedback.clamp(0.0, 0.92) as f64;
            let echoes = if fb < 0.05 {
                1.5
            } else {
                (-5.5 / fb.ln()).clamp(1.5, 14.0)
            };
            let delay_tail = (delay_s * echoes).min(4.5);
            let rev_tail = if p.reverb > 0.02 { 2.2 } else { 0.0 };
            delay_tail.max(rev_tail)
        }
        EffectType::Delay => {
            let delay_s = p.rate.duration_secs(bpm);
            let fb = p.feedback.clamp(0.0, 0.92) as f64;
            let echoes = if fb < 0.05 {
                1.5
            } else {
                (-5.5 / fb.ln()).clamp(1.5, 16.0)
            };
            (delay_s * echoes).min(5.0)
        }
        EffectType::Shimmer => (1.8 + p.reverb as f64 * 2.8 + p.feedback as f64 * 1.2).min(5.2),
        EffectType::Freeze => (0.8 + p.reverb as f64 * 3.2).min(4.2),
        EffectType::Riser => {
            if p.riser_lead_in {
                0.0
            } else {
                (0.6 + p.reverb as f64 * 1.6).min(2.4)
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
            if p.reverb > 0.02 {
                (1.1 + p.reverb as f64 * 2.0).min(3.4)
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

fn apply_stutter_lead_in(
    out_l: &mut [f32],
    out_r: &mut [f32],
    touched: &mut [bool],
    start: usize,
    end: usize,
    sr: f32,
    bpm: f64,
    params: &EffectParams,
    reg_gain: f32,
) {
    let total_len = out_l.len().min(out_r.len());
    if end <= start + 16 || end > total_len {
        return;
    }

    let reg_len = end - start;
    let slice_len = ((params.rate.duration_secs(bpm) * sr as f64).round() as usize)
        .clamp(64, (sr * 2.0) as usize);
    let repeats = (params.repeats as usize).clamp(1, 8);
    let pre_total = repeats * slice_len;

    let grab_len = slice_len.min(reg_len);
    let onset_off = find_stutter_slice_offset(&out_l[start..end], &out_r[start..end], grab_len);
    let src_start = start + onset_off;
    let src_end = (src_start + grab_len).min(end);
    let src_l: Vec<f32> = out_l[src_start..src_end].to_vec();
    let src_r: Vec<f32> = out_r[src_start..src_end].to_vec();
    let src_n = src_l.len();
    if src_n < 16 {
        return;
    }

    let gate_len = ((slice_len as f32) * params.duty.clamp(0.10, 0.95))
        .round()
        .clamp(16.0, slice_len as f32) as usize;
    let fade_in_s = ((0.003 * sr) as usize).clamp(8, (gate_len / 4).max(8));
    let fade_out_s = ((0.007 * sr) as usize).clamp(12, (gate_len / 3).max(12));

    let level = params.mix.clamp(0.0, 1.0) * reg_gain;
    let fade_in_amt = params.fade_in.clamp(0.0, 1.0);
    let pan = params.pan.clamp(-1.0, 1.0);
    let pan_angle = (pan + 1.0) * 0.25 * PI;
    let pan_l = pan_angle.cos() * SQRT_2;
    let pan_r = pan_angle.sin() * SQRT_2;

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    let tail_len = if rev_amt > 0.01 {
        ((1.1 + rev_amt * 2.0) * sr) as usize
    } else {
        0
    };

    let render_len = pre_total + tail_len;
    let mut wet_l = vec![0.0_f32; render_len];
    let mut wet_r = vec![0.0_f32; render_len];

    let use_filter = params.tone < 0.97;
    let cutoff = 600.0 * (30.0_f32).powf(params.tone.clamp(0.0, 1.0));
    let mut lp_l = Biquad::lowpass(sr, cutoff, 0.707);
    let mut lp_r = Biquad::lowpass(sr, cutoff, 0.707);

    for rep in 0..repeats {
        let t_rep = (rep as f32 + 1.0) / (repeats as f32 + 0.35);
        let ramp = 1.0 - fade_in_amt + fade_in_amt * (t_rep * t_rep);
        let hit_gain = level * ramp;
        let base_idx = rep * slice_len;

        for pos in 0..slice_len {
            let (sl, sr_s) = if pos < gate_len && pos < src_n {
                let env = asym_slice_env(pos, gate_len.min(src_n), fade_in_s, fade_out_s);
                let l = src_l[pos] * env * hit_gain * pan_l;
                let r = src_r[pos] * env * hit_gain * pan_r;
                (l, r)
            } else {
                (0.0, 0.0)
            };

            let out_idx = base_idx + pos;
            if use_filter {
                wet_l[out_idx] = lp_l.process(sl);
                wet_r[out_idx] = lp_r.process(sr_s);
            } else {
                wet_l[out_idx] = sl;
                wet_r[out_idx] = sr_s;
            }
        }
    }

    if rev_amt > 0.01 {
        let mut rev = StereoReverb::new(sr);
        let mut rev_hp_l = Biquad::highpass(sr, 220.0, 0.707);
        let mut rev_hp_r = Biquad::highpass(sr, 220.0, 0.707);
        let room = 0.68 + rev_amt * 0.26;
        let damp = 0.22 + (1.0 - params.tone.clamp(0.0, 1.0)) * 0.45;
        let rev_gain = rev_amt * 1.05;
        let dry_trim = 1.0 - rev_amt * 0.18;

        for i in 0..render_len {
            let in_l = if i < pre_total { wet_l[i] } else { 0.0 };
            let in_r = if i < pre_total { wet_r[i] } else { 0.0 };
            let (rl, rr) = rev.process(in_l, in_r, room, damp);
            let fl = rev_hp_l.process(rl) * rev_gain;
            let fr = rev_hp_r.process(rr) * rev_gain;
            wet_l[i] = in_l * dry_trim + fl;
            wet_r[i] = in_r * dry_trim + fr;
        }
    }

    let write_origin = start as isize - pre_total as isize;
    for i in 0..render_len {
        let dst = write_origin + i as isize;
        if dst < 0 {
            continue;
        }
        let dst_u = dst as usize;
        if dst_u >= total_len {
            break;
        }
        let tail_fade = if tail_len > 64 && i >= render_len.saturating_sub(512) {
            (render_len - 1 - i) as f32 / 512.0
        } else {
            1.0
        };
        out_l[dst_u] += wet_l[i] * tail_fade;
        out_r[dst_u] += wet_r[i] * tail_fade;
        touched[dst_u] = true;
    }
}

fn render_stutter(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let mut slice_len = (params.rate.duration_secs(bpm) * sr as f64).round() as usize;
    slice_len = slice_len.max(64);
    while slice_len > n / 2 && slice_len > 128 {
        slice_len /= 2;
    }
    slice_len = slice_len.clamp(64, n.max(64));

    let gate_len = ((slice_len as f32) * params.duty.clamp(0.10, 0.95))
        .round()
        .clamp(16.0, slice_len as f32) as usize;

    let fade_in = ((0.0025 * sr) as usize).clamp(8, (gate_len / 4).max(8));
    let fade_out = ((0.005 * sr) as usize).clamp(12, (gate_len / 3).max(12));

    let src_offset = find_stutter_slice_offset(in_l, in_r, slice_len);

    let use_filter = params.tone < 0.97;
    let cutoff = 600.0 * (30.0_f32).powf(params.tone.clamp(0.0, 1.0));
    let mut lp_l = Biquad::lowpass(sr, cutoff, 0.707);
    let mut lp_r = Biquad::lowpass(sr, cutoff, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let total_repeats = ((n + slice_len - 1) / slice_len).max(1) as f32;

    for i in 0..n {
        let rep_idx = (i / slice_len) as f32;
        let pos_in_slice = i % slice_len;
        let norm_rep = if total_repeats > 1.0 {
            (rep_idx / (total_repeats - 1.0)).min(1.0)
        } else {
            0.0
        };
        let decay = 1.0 - (params.depth * 0.80) * norm_rep;

        let (sl, sr_s) = if pos_in_slice < gate_len {
            let src_i = (src_offset + pos_in_slice).min(n - 1);
            let env = asym_slice_env(pos_in_slice, gate_len, fade_in, fade_out);
            (in_l[src_i] * env * decay, in_r[src_i] * env * decay)
        } else {
            (0.0, 0.0)
        };

        if use_filter {
            wet_l[i] = lp_l.process(sl);
            wet_r[i] = lp_r.process(sr_s);
        } else {
            wet_l[i] = sl;
            wet_r[i] = sr_s;
        }
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.1 + rev_amt * 2.0) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let mut rev_hp_l = Biquad::highpass(sr, 220.0, 0.707);
    let mut rev_hp_r = Biquad::highpass(sr, 220.0, 0.707);

    let room = 0.68 + rev_amt * 0.26;
    let damp = 0.22 + (1.0 - params.tone.clamp(0.0, 1.0)) * 0.45;
    let rev_gain = rev_amt * 1.05;
    let dry_trim = 1.0 - rev_amt * 0.22;

    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], room, damp);
        let fl = rev_hp_l.process(rl);
        let fr = rev_hp_r.process(rr);
        wet_l[i] = wet_l[i] * dry_trim + fl * rev_gain;
        wet_r[i] = wet_r[i] * dry_trim + fr * rev_gain;
    }

    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rev_hp_l.process(rl) * rev_gain;
        tail_r[i] = rev_hp_r.process(rr) * rev_gain;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

#[inline]
fn asym_slice_env(pos: usize, len: usize, fade_in: usize, fade_out: usize) -> f32 {
    if len == 0 {
        return 0.0;
    }
    let mut g = 1.0_f32;
    if fade_in > 0 && pos < fade_in {
        let t = pos as f32 / fade_in as f32;
        g *= 0.5 * (1.0 - (PI * t).cos());
    }
    if fade_out > 0 && pos + fade_out >= len {
        let rem = len.saturating_sub(1).saturating_sub(pos);
        let t = rem as f32 / fade_out as f32;
        g *= 0.5 * (1.0 - (PI * t).cos());
    }
    g
}

fn find_stutter_slice_offset(in_l: &[f32], in_r: &[f32], slice_len: usize) -> usize {
    let n = in_l.len().min(in_r.len());
    if n <= slice_len {
        return 0;
    }

    let rms_window = |start: usize, len: usize| -> f32 {
        let end = (start + len).min(n);
        if end <= start {
            return 0.0;
        }
        let mut sum = 0.0_f32;
        let step = ((end - start) / 128).max(1);
        let mut count = 0usize;
        let mut idx = start;
        while idx < end {
            let m = 0.5 * (in_l[idx] + in_r[idx]);
            sum += m * m;
            count += 1;
            idx += step;
        }
        (sum / count.max(1) as f32).sqrt()
    };

    let first_rms = rms_window(0, slice_len);
    let max_offset = n.saturating_sub(slice_len);
    let hop = (slice_len / 4).max(32);

    let mut peak_rms = first_rms;
    let mut peak_offset = 0usize;
    let mut pos = hop;
    while pos <= max_offset {
        let r = rms_window(pos, slice_len);
        if r > peak_rms {
            peak_rms = r;
            peak_offset = pos;
        }
        pos += hop;
    }

    if first_rms >= peak_rms * 0.28 && first_rms >= 0.008 {
        return 0;
    }
    if peak_rms < 0.004 {
        return 0;
    }

    let thresh = (peak_rms * 0.45).max(0.01);
    let mut scan = hop;
    while scan <= max_offset {
        if rms_window(scan, slice_len) >= thresh {
            return scan;
        }
        scan += hop;
    }
    peak_offset
}

fn render_throw(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let delay_s = params.rate.duration_secs(bpm);
    let delay_samples_l = (delay_s * sr as f64).round().clamp(32.0, (sr * 2.5) as f64) as f32;
    let ping_offset = 1.0 - params.width * 0.25;
    let delay_samples_r = (delay_samples_l * ping_offset).max(32.0);

    let max_d = (delay_samples_l.max(delay_samples_r) as usize) + 64;
    let mut dl_l = FractionalDelay::new(max_d);
    let mut dl_r = FractionalDelay::new(max_d);

    let lp_freq = 750.0 * (18.0_f32).powf(params.tone);
    let hp_freq = 120.0 + (1.0 - params.tone) * 180.0;
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.75);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.75);
    let mut hp_l = Biquad::highpass(sr, hp_freq, 0.707);
    let mut hp_r = Biquad::highpass(sr, hp_freq, 0.707);

    let mut reverb = StereoReverb::new(sr);
    let fb = params.feedback.clamp(0.0, 0.90);
    let rev_amt = params.reverb.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);

    let tail_secs = if fb < 0.05 {
        (delay_s * 1.5).max(if rev_amt > 0.02 { 2.0 } else { 0.5 })
    } else {
        let echoes = (-5.5 / (fb as f64).ln()).clamp(1.5, 14.0);
        (delay_s * echoes)
            .min(4.5)
            .max(if rev_amt > 0.02 { 2.2 } else { 0.5 })
    };
    let tail_len = (tail_secs * sr as f64).round() as usize;

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];

    let in_fade = ((0.006 * sr) as usize).min(n / 4).max(4);

    for i in 0..(n + tail_len) {
        let (x_l, x_r) = if i < n {
            let env = crossfade_gain(i, n, in_fade);
            (in_l[i] * env, in_r[i] * env)
        } else {
            (0.0, 0.0)
        };

        let tap_l = dl_l.read_cubic(delay_samples_l);
        let tap_r = dl_r.read_cubic(delay_samples_r);

        let filt_l = hp_l.process(lp_l.process(tap_l));
        let filt_r = hp_r.process(lp_r.process(tap_r));

        let fb_l = filt_l * (1.0 - width * 0.75) + filt_r * (width * 0.75);
        let fb_r = filt_r * (1.0 - width * 0.75) + filt_l * (width * 0.75);

        dl_l.push(x_l + fb_l * fb);
        dl_r.push(x_r + fb_r * fb);

        let mut out_l = filt_l;
        let mut out_r = filt_r;

        if rev_amt > 0.01 {
            let (rv_l, rv_r) = reverb.process(
                x_l * 0.4 + filt_l * 0.8,
                x_r * 0.4 + filt_r * 0.8,
                0.72,
                0.35 + (1.0 - params.tone) * 0.35,
            );
            out_l += rv_l * rev_amt;
            out_r += rv_r * rev_amt;
        }

        if i < n {
            wet_l[i] = out_l;
            wet_r[i] = out_r;
        } else {
            let ti = i - n;
            tail_l[ti] = out_l;
            tail_r[ti] = out_r;
        }
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: true,
    }
}

fn render_pitch_effect(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    params: &EffectParams,
    is_high: bool,
) -> RegionWetResult {
    let n = in_l.len();
    let semis = if is_high {
        params.pitch_semitones.clamp(1.0, 12.0)
    } else {
        params.pitch_semitones.clamp(-12.0, -1.0)
    };

    let (mut wet_l, mut wet_r) = ola_pitch_shift(in_l, in_r, sr, semis);

    if is_high {
        let mut hp_l = Biquad::highpass(sr, 170.0, 0.707);
        let mut hp_r = Biquad::highpass(sr, 170.0, 0.707);
        let shelf_gain = -2.0 + params.tone * 7.5;
        let mut hs_l = Biquad::high_shelf(sr, 3800.0, shelf_gain, 0.9);
        let mut hs_r = Biquad::high_shelf(sr, 3800.0, shelf_gain, 0.9);
        for i in 0..n {
            wet_l[i] = hs_l.process(hp_l.process(wet_l[i]));
            wet_r[i] = hs_r.process(hp_r.process(wet_r[i]));
        }
    } else {
        let lp_freq = 1100.0 + params.tone * 10500.0;
        let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.72);
        let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.72);
        let low_boost = 1.5 + (1.0 - params.tone) * 3.5;
        let mut ls_l = Biquad::low_shelf(sr, 180.0, low_boost, 0.85);
        let mut ls_r = Biquad::low_shelf(sr, 180.0, low_boost, 0.85);
        for i in 0..n {
            wet_l[i] = lp_l.process(ls_l.process(wet_l[i]));
            wet_r[i] = lp_r.process(ls_r.process(wet_r[i]));
        }
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.0 + rev_amt * 1.5) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let damp = if is_high { 0.22 } else { 0.58 };

    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], 0.65, damp);
        wet_l[i] = wet_l[i] * (1.0 - rev_amt * 0.25) + rl * rev_amt * 0.85;
        wet_r[i] = wet_r[i] * (1.0 - rev_amt * 0.25) + rr * rev_amt * 0.85;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, 0.65, damp);
        tail_l[i] = rl * rev_amt * 0.85;
        tail_r[i] = rr * rev_amt * 0.85;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_chop(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    start_sample: usize,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let period_samples = (params.rate.duration_secs(bpm) * sr as f64).max(32.0);
    let duty = params.duty.clamp(0.10, 0.95) as f64;
    let floor_gain = 1.0 - params.depth.clamp(0.0, 1.0);

    let mut smoother = OnePole::new(sr, 2.8, 1.0);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    for i in 0..n {
        let abs_sample = (start_sample + i) as f64;
        let phase = (abs_sample % period_samples) / period_samples;
        let target = if phase < duty { 1.0 } else { floor_gain };
        let g = smoother.process(target);
        wet_l[i] = in_l[i] * g;
        wet_r[i] = in_r[i] * g;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_dirt(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let drive = params.drive.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);

    let lp_freq = 1200.0 * (14.0_f32).powf(tone);
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.72);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.72);
    let mut dc_l = Biquad::highpass(sr, 28.0, 0.707);
    let mut dc_r = Biquad::highpass(sr, 28.0, 0.707);
    let mut aa_l = Biquad::lowpass(sr * 2.0, sr * 0.42, 0.707);
    let mut aa_r = Biquad::lowpass(sr * 2.0, sr * 0.42, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let crush_step = (1.0 + drive * 22.0).round() as usize;
    let quant_levels = (2.0_f32).powf(14.0 - drive * 10.5);
    let mut hold_l = 0.0_f32;
    let mut hold_r = 0.0_f32;
    let mut prev_l = if n > 0 { in_l[0] } else { 0.0 };
    let mut prev_r = if n > 0 { in_r[0] } else { 0.0 };

    let shape_sample = |x: f32, dt: DirtType| -> f32 {
        match dt {
            DirtType::Tube => {
                let pre = 1.4 + drive * 11.0;
                let g = x * pre;
                let asym = g + 0.18 * g * g.abs().min(2.0);
                asym.tanh() * (1.0 / (1.0 + drive * 0.45))
            }
            DirtType::Tape => {
                let pre = 1.2 + drive * 7.5;
                let g = x * pre;
                let sat = (2.0 / PI) * (g * 1.45).atan();
                sat * (1.0 / (1.0 + drive * 0.25))
            }
            DirtType::Fuzz => {
                let pre = 2.5 + drive * 24.0;
                let g = x * pre;
                let clipped = (g + 0.12 * g.abs()).clamp(-1.0, 1.0);
                let smooth = clipped - (clipped * clipped * clipped) * 0.15;
                smooth * 0.72
            }
            DirtType::Crush => x,
        }
    };

    for i in 0..n {
        let (sl, sr_s) = if params.dirt_type == DirtType::Crush {
            if i % crush_step.max(1) == 0 {
                hold_l = (in_l[i] * quant_levels).round() / quant_levels;
                hold_r = (in_r[i] * quant_levels).round() / quant_levels;
            }
            (hold_l, hold_r)
        } else {
            let mid_l = 0.5 * (prev_l + in_l[i]);
            let mid_r = 0.5 * (prev_r + in_r[i]);
            prev_l = in_l[i];
            prev_r = in_r[i];
            let _ = aa_l.process(shape_sample(mid_l, params.dirt_type));
            let _ = aa_r.process(shape_sample(mid_r, params.dirt_type));
            let out_l = aa_l.process(shape_sample(in_l[i], params.dirt_type));
            let out_r = aa_r.process(shape_sample(in_r[i], params.dirt_type));
            (out_l, out_r)
        };

        wet_l[i] = lp_l.process(dc_l.process(sl));
        wet_r[i] = lp_r.process(dc_r.process(sr_s));
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_phone(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    seed: u64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let tone = params.tone.clamp(0.0, 1.0);
    let drive = params.drive.clamp(0.0, 1.0);
    let noise_amt = params.depth.clamp(0.0, 1.0);

    let hp_freq = 360.0 + tone * 340.0;
    let lp_freq = 2100.0 + tone * 1900.0;
    let bp_freq = 1050.0 + tone * 950.0;

    let mut hp1 = Biquad::highpass(sr, hp_freq, 0.8);
    let mut hp2 = Biquad::highpass(sr, hp_freq, 0.8);
    let mut lp1 = Biquad::lowpass(sr, lp_freq, 0.85);
    let mut lp2 = Biquad::lowpass(sr, lp_freq, 0.85);
    let mut bp = Biquad::bandpass(sr, bp_freq, 1.4);

    let mut rng = FastRng::new(seed ^ 0x5048_4F4E_4501);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let pre = 1.6 + drive * 6.5;

    for i in 0..n {
        let mono = 0.5 * (in_l[i] + in_r[i]);
        let band = lp2.process(lp1.process(hp2.process(hp1.process(mono))));
        let mid = bp.process(band);
        let shaped = band * 0.72 + mid * 0.65;

        let driven = (shaped * pre).tanh() * (1.0 / (1.0 + drive * 0.35)) * 1.15;

        let hiss = rng.next_f32_bipolar() * 0.008 * noise_amt;
        let pop = if (rng.next_u64() & 0x1FFF) == 0 {
            rng.next_f32_bipolar() * 0.09 * noise_amt
        } else {
            0.0
        };

        let out = driven + hiss + pop;
        wet_l[i] = out;
        wet_r[i] = out;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_doubler(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let width = params.width.clamp(0.0, 1.0);
    let depth = params.depth.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);

    let max_delay = ((0.045 * sr) as usize).max(256);
    let mut dl_l = FractionalDelay::new(max_delay);
    let mut dl_r = FractionalDelay::new(max_delay);

    let base_l_ms = 6.5 + width * 10.5;
    let base_r_ms = 11.5 + width * 14.5;
    let mod_depth_ms = 0.4 + depth * 2.4;

    let lp_freq = 2500.0 + tone * 14500.0;
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let lfo_rate_l = 0.37 / sr;
    let lfo_rate_r = 0.53 / sr;

    for i in 0..n {
        let mono = 0.5 * (in_l[i] + in_r[i]);
        let src_l = in_l[i] * 0.65 + mono * 0.35;
        let src_r = in_r[i] * 0.65 + mono * 0.35;
        dl_l.push(src_l);
        dl_r.push(src_r);

        let lfo_l = (TAU * (i as f32) * lfo_rate_l).sin();
        let lfo_r = (TAU * (i as f32) * lfo_rate_r + 1.4).sin();

        let d_l = ((base_l_ms + lfo_l * mod_depth_ms) * 0.001 * sr).max(2.0);
        let d_r = ((base_r_ms + lfo_r * mod_depth_ms) * 0.001 * sr).max(2.0);

        let voice_l = lp_l.process(dl_l.read_cubic(d_l));
        let voice_r = lp_r.process(dl_r.read_cubic(d_r));

        wet_l[i] = voice_l * 0.85 + in_l[i] * 0.32;
        wet_r[i] = voice_r * 0.85 + in_r[i] * 0.32;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_tape_stop(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let hold = params.start_hold.clamp(0.0, 0.85) as f64;
    let bend = params.bend.clamp(-1.0, 1.0) as f64;
    let exp = 2.0_f64.powf(bend * 2.0);
    let darken = params.tone.clamp(0.0, 1.0);

    let mut lp_l = Biquad::lowpass(sr, 18000.0, 0.707);
    let mut lp_r = Biquad::lowpass(sr, 18000.0, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut read_pos = 0.0_f64;

    let inv_n = 1.0 / (n.saturating_sub(1).max(1) as f64);

    for i in 0..n {
        let t = (i as f64) * inv_n;
        let speed = if t < hold {
            1.0
        } else {
            let u = ((t - hold) / (1.0 - hold).max(0.01)).clamp(0.0, 1.0);
            (1.0 - u.powf(exp)).clamp(0.0, 1.0)
        };

        let sample_l = read_interpolated(in_l, read_pos);
        let sample_r = read_interpolated(in_r, read_pos);
        read_pos += speed;

        if i % 16 == 0 {
            let min_fc = 320.0 + (1.0 - darken) * 3200.0;
            let fc = min_fc + (18000.0 - min_fc) * (speed as f32).powf(1.2);
            lp_l.set_lowpass(sr, fc, 0.707);
            lp_r.set_lowpass(sr, fc, 0.707);
        }

        let stop_amp = ((speed as f32) / 0.08).clamp(0.0, 1.0);
        wet_l[i] = lp_l.process(sample_l) * stop_amp;
        wet_r[i] = lp_r.process(sample_r) * stop_amp;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_reverse(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let fade = ((0.014 * sr) as usize).min(n / 4).max(8);

    let lp_freq = 1600.0 + params.tone * 16400.0;
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    for i in 0..n {
        let rev_idx = n - 1 - i;
        let env = crossfade_gain(i, n, fade);
        wet_l[i] = lp_l.process(in_l[rev_idx] * env);
        wet_r[i] = lp_r.process(in_r[rev_idx] * env);
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((0.9 + rev_amt * 1.5) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);

    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], 0.68, 0.35);
        wet_l[i] = wet_l[i] * (1.0 - rev_amt * 0.25) + rl * rev_amt * 0.8;
        wet_r[i] = wet_r[i] * (1.0 - rev_amt * 0.25) + rr * rev_amt * 0.8;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, 0.68, 0.35);
        tail_l[i] = rl * rev_amt * 0.8;
        tail_r[i] = rr * rev_amt * 0.8;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn apply_back_verb(
    out_l: &mut [f32],
    out_r: &mut [f32],
    touched: &mut [bool],
    start: usize,
    end: usize,
    sr: f32,
    params: &EffectParams,
    reg_gain: f32,
) {
    let total_len = out_l.len().min(out_r.len());
    if end <= start + 16 || end > total_len || start < 32 {
        return;
    }

    let reg_len = end - start;
    let grab_len = reg_len.min(((0.65 * sr) as usize).max(64));
    let onset_off =
        find_stutter_slice_offset(&out_l[start..end], &out_r[start..end], grab_len.min(reg_len));
    let src_start = start + onset_off;
    let src_end = (src_start + grab_len).min(end);
    let src_n = src_end.saturating_sub(src_start);
    if src_n < 16 {
        return;
    }

    let size = params.reverb.clamp(0.0, 1.0);
    let swell_sec = 0.45 + (size as f64) * 2.40;
    let swell_len = (swell_sec * sr as f64).round() as usize;
    let work_len = src_n + swell_len;

    let fade = ((0.012 * sr) as usize).min(src_n / 4).max(8);
    let mut rev_in_l = vec![0.0_f32; src_n];
    let mut rev_in_r = vec![0.0_f32; src_n];
    for i in 0..src_n {
        let env = crossfade_gain(i, src_n, fade);
        let idx = src_end - 1 - i;
        rev_in_l[i] = out_l[idx] * env;
        rev_in_r[i] = out_r[idx] * env;
    }

    let mut reverb = StereoReverb::new(sr);
    let hp_freq = 180.0 + (1.0 - params.tone.clamp(0.0, 1.0)) * 140.0;
    let lp_freq = 1400.0 + params.tone.clamp(0.0, 1.0) * 14600.0;
    let mut hp_l = Biquad::highpass(sr, hp_freq, 0.707);
    let mut hp_r = Biquad::highpass(sr, hp_freq, 0.707);
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.707);

    let room = 0.76 + size * 0.21;
    let damp = 0.16 + (1.0 - params.tone.clamp(0.0, 1.0)) * 0.48;

    let mut wet_l = vec![0.0_f32; work_len];
    let mut wet_r = vec![0.0_f32; work_len];

    for i in 0..work_len {
        let (il, ir) = if i < src_n {
            (rev_in_l[i], rev_in_r[i])
        } else {
            (0.0, 0.0)
        };
        let (rl, rr) = reverb.process(il, ir, room, damp);
        wet_l[i] = lp_l.process(hp_l.process(rl));
        wet_r[i] = lp_r.process(hp_r.process(rr));
    }

    let width = params.width.clamp(0.0, 1.0);
    let level = params.mix.clamp(0.0, 1.0) * 1.15 * reg_gain;

    let tail_slice_start = src_n.min(work_len.saturating_sub(1));
    let avail = work_len.saturating_sub(tail_slice_start).min(swell_len);
    if avail < 16 {
        return;
    }

    let end_fade_out = ((0.014 * sr) as usize).clamp(16, avail / 6);
    let start_fade_in = ((0.045 * sr) as usize).clamp(32, avail / 3);
    let write_origin = start as isize - avail as isize;

    for i in 0..avail {
        let dst = write_origin + i as isize;
        if dst < 0 {
            continue;
        }
        let dst_u = dst as usize;
        if dst_u >= total_len {
            break;
        }

        let src_i = tail_slice_start + (avail - 1 - i);
        let raw_l = wet_l[src_i];
        let raw_r = wet_r[src_i];

        let mid = 0.5 * (raw_l + raw_r);
        let side = 0.5 * (raw_l - raw_r) * (width * 1.5);
        let l = mid + side;
        let r = mid - side;

        let mut env = 1.0_f32;
        if i < start_fade_in {
            let t = i as f32 / start_fade_in as f32;
            env *= 0.5 * (1.0 - (PI * t).cos());
        }
        if i + end_fade_out >= avail {
            let rem = avail.saturating_sub(1).saturating_sub(i);
            let t = rem as f32 / end_fade_out as f32;
            env *= 0.5 * (1.0 - (PI * t).cos());
        }

        out_l[dst_u] += l * env * level;
        out_r[dst_u] += r * env * level;
        touched[dst_u] = true;
    }
}

fn render_underwater(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let tone = params.tone.clamp(0.0, 1.0);
    let wobble = params.depth.clamp(0.0, 1.0);
    let rev_amt = params.reverb.clamp(0.0, 1.0);

    let base_fc = 240.0 * (7.5_f32).powf(tone);
    let q = 0.78 + wobble * 0.35;

    let mut lp1_l = Biquad::lowpass(sr, base_fc, q);
    let mut lp2_l = Biquad::lowpass(sr, base_fc, 0.707);
    let mut lp1_r = Biquad::lowpass(sr, base_fc, q);
    let mut lp2_r = Biquad::lowpass(sr, base_fc, 0.707);

    let mut ls_l = Biquad::low_shelf(sr, 170.0, 2.2, 0.85);
    let mut ls_r = Biquad::low_shelf(sr, 170.0, 2.2, 0.85);

    let max_delay = ((0.03 * sr) as usize).max(128);
    let mut dl_l = FractionalDelay::new(max_delay);
    let mut dl_r = FractionalDelay::new(max_delay);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let lfo_fc_rate = 0.42 / sr;
    let lfo_chorus_l = 0.55 / sr;
    let lfo_chorus_r = 0.67 / sr;

    for i in 0..n {
        if i % 32 == 0 && wobble > 0.01 {
            let lfo = (TAU * (i as f32) * lfo_fc_rate).sin();
            let mod_ratio = 2.0_f32.powf(lfo * wobble * 0.42);
            let fc = (base_fc * mod_ratio).clamp(160.0, 3200.0);
            lp1_l.set_lowpass(sr, fc, q);
            lp2_l.set_lowpass(sr, fc, 0.707);
            lp1_r.set_lowpass(sr, fc, q);
            lp2_r.set_lowpass(sr, fc, 0.707);
        }

        let fl = ls_l.process(lp2_l.process(lp1_l.process(in_l[i])));
        let fr = ls_r.process(lp2_r.process(lp1_r.process(in_r[i])));

        if wobble > 0.02 {
            dl_l.push(fl);
            dl_r.push(fr);
            let cl = (TAU * (i as f32) * lfo_chorus_l).sin();
            let cr = (TAU * (i as f32) * lfo_chorus_r + 1.1).sin();
            let d_l = ((5.5 + cl * wobble * 2.8) * 0.001 * sr).max(2.0);
            let d_r = ((7.5 + cr * wobble * 2.8) * 0.001 * sr).max(2.0);
            let wl = dl_l.read_cubic(d_l);
            let wr = dl_r.read_cubic(d_r);
            wet_l[i] = (fl * 0.68 + wl * 0.42) * 1.12;
            wet_r[i] = (fr * 0.68 + wr * 0.42) * 1.12;
        } else {
            wet_l[i] = fl * 1.12;
            wet_r[i] = fr * 1.12;
        }
    }

    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.1 + rev_amt * 1.8) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let mut rlp_l = Biquad::lowpass(sr, (base_fc * 1.35).clamp(350.0, 2400.0), 0.707);
    let mut rlp_r = Biquad::lowpass(sr, (base_fc * 1.35).clamp(350.0, 2400.0), 0.707);

    let room = 0.72 + rev_amt * 0.22;
    let damp = 0.78;
    let rev_gain = rev_amt * 0.95;
    let dry_trim = 1.0 - rev_amt * 0.25;

    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], room, damp);
        wet_l[i] = wet_l[i] * dry_trim + rlp_l.process(rl) * rev_gain;
        wet_r[i] = wet_r[i] * dry_trim + rlp_r.process(rr) * rev_gain;
    }

    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rlp_l.process(rl) * rev_gain;
        tail_r[i] = rlp_r.process(rr) * rev_gain;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_halftime(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }
    let loop_len = ((params.rate.duration_secs(bpm) * sr as f64).round() as usize)
        .clamp(((0.12 * sr) as usize).max(128), n.max(256));
    let smooth = params.duty.clamp(0.10, 0.95);
    let fade = (((0.008 + smooth * 0.032) * sr) as usize).clamp(32, (loop_len / 3).max(32));

    let cutoff = 750.0 * (22.0_f32).powf(params.tone.clamp(0.0, 1.0));
    let mut lp_l = Biquad::lowpass(sr, cutoff, 0.72);
    let mut lp_r = Biquad::lowpass(sr, cutoff, 0.72);
    let mut ls_l = Biquad::low_shelf(sr, 160.0, 1.8, 0.85);
    let mut ls_r = Biquad::low_shelf(sr, 160.0, 1.8, 0.85);

    let mut raw_l = vec![0.0_f32; n];
    let mut raw_r = vec![0.0_f32; n];

    let mut block_start = 0usize;
    while block_start < n {
        let block_end = (block_start + loop_len).min(n);
        let blen = block_end - block_start;
        let bfade = fade.min(blen / 2).max(8);

        for i in 0..blen {
            let src_pos = (block_start as f64) + (i as f64) * 0.5;
            let sl = read_interpolated(in_l, src_pos);
            let sr_s = read_interpolated(in_r, src_pos);
            let w_in = if block_start > 0 && i < bfade {
                let t = i as f32 / bfade as f32;
                0.5 * (1.0 - (PI * t).cos())
            } else {
                1.0
            };
            raw_l[block_start + i] += sl * w_in;
            raw_r[block_start + i] += sr_s * w_in;
        }

        if block_end < n {
            let ov = fade.min(n - block_end).min(loop_len / 2);
            for j in 0..ov {
                let src_pos = (block_start as f64) + ((blen + j) as f64) * 0.5;
                let sl = read_interpolated(in_l, src_pos);
                let sr_s = read_interpolated(in_r, src_pos);
                let t = j as f32 / ov.max(1) as f32;
                let w_out = 0.5 * (1.0 + (PI * t).cos());
                raw_l[block_end + j] += sl * w_out;
                raw_r[block_end + j] += sr_s * w_out;
            }
        }
        block_start += loop_len;
    }

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    for i in 0..n {
        wet_l[i] = ls_l.process(lp_l.process(raw_l[i]));
        wet_r[i] = ls_r.process(lp_r.process(raw_r[i]));
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }
    let tail_len = ((1.0 + rev_amt * 1.6) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let room = 0.70 + rev_amt * 0.24;
    let damp = 0.52;
    let rev_gain = rev_amt * 0.85;
    let dry_trim = 1.0 - rev_amt * 0.20;
    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], room, damp);
        wet_l[i] = wet_l[i] * dry_trim + rl * rev_gain;
        wet_r[i] = wet_r[i] * dry_trim + rr * rev_gain;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rl * rev_gain;
        tail_r[i] = rr * rev_gain;
    }
    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_tape_start(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }
    let end_hold = params.start_hold.clamp(0.0, 0.85) as f64;
    let ramp_end = (1.0 - end_hold).max(0.15);
    let bend = params.bend.clamp(-1.0, 1.0) as f64;
    let exp = 2.0_f64.powf(bend * 2.0);
    let darken = params.tone.clamp(0.0, 1.0);
    let inv_n = 1.0 / (n.saturating_sub(1).max(1) as f64);

    let mut speeds = vec![1.0_f64; n];
    let mut total_advance = 0.0_f64;
    for i in 0..n {
        let t = (i as f64) * inv_n;
        let speed = if t < ramp_end {
            ((t / ramp_end).clamp(0.0, 1.0)).powf(exp).clamp(0.0, 1.0)
        } else {
            1.0
        };
        speeds[i] = speed;
        total_advance += speed;
    }
    let mut read_pos = ((n.saturating_sub(1)) as f64 - total_advance).max(0.0);
    let mut lp_l = Biquad::lowpass(sr, 400.0, 0.707);
    let mut lp_r = Biquad::lowpass(sr, 400.0, 0.707);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    for i in 0..n {
        let speed = speeds[i];
        let sample_l = read_interpolated(in_l, read_pos);
        let sample_r = read_interpolated(in_r, read_pos);
        read_pos += speed;
        if i % 16 == 0 {
            let min_fc = 320.0 + (1.0 - darken) * 3200.0;
            let fc = min_fc + (18000.0 - min_fc) * (speed as f32).powf(1.2);
            lp_l.set_lowpass(sr, fc, 0.707);
            lp_r.set_lowpass(sr, fc, 0.707);
        }
        let start_amp = ((speed as f32) / 0.08).clamp(0.0, 1.0);
        wet_l[i] = lp_l.process(sample_l) * start_amp;
        wet_r[i] = lp_r.process(sample_r) * start_amp;
    }
    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_harmonies(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }
    let voice_count = (params.voices as usize).clamp(2, 4);
    let fallback_intervals = params.harmony_scale.intervals();
    let width = params.width.clamp(0.0, 1.0);
    let pan_slots: [f32; 4] = [-0.82, 0.82, -0.42, 0.42];
    let voice_gains: [f32; 4] = [0.62, 0.56, 0.46, 0.42];

    let mut choir_l = vec![0.0_f32; n];
    let mut choir_r = vec![0.0_f32; n];

    let diatonic_cfg = params
        .harmony_key
        .root_pc()
        .and_then(|root| params.harmony_scale.diatonic_degrees().map(|deg| (root, deg)));

    if let Some((key_root, degrees)) = diatonic_cfg {
        let block_len = ((0.14 * sr) as usize).clamp(2048, n.max(2048));
        let hop = (block_len / 2).max(512);
        let mut mono = vec![0.0_f32; n];
        for i in 0..n {
            mono[i] = 0.5 * (in_l[i] + in_r[i]);
        }

        let mut acc_l = vec![0.0_f32; n];
        let mut acc_r = vec![0.0_f32; n];
        let mut acc_w = vec![0.0_f32; n];
        let mut last_intervals = fallback_intervals;

        let mut pos = 0usize;
        while pos < n {
            let b_end = (pos + block_len).min(n);
            let blen = b_end - pos;
            if blen < 32 {
                break;
            }
            if let Some(hz) = detect_pitch_hz(&mono[pos..b_end], sr) {
                last_intervals = diatonic_voice_intervals(hz, key_root, &degrees);
            }

            let mut blk_l = vec![0.0_f32; blen];
            let mut blk_r = vec![0.0_f32; blen];
            for v in 0..voice_count {
                let (vl, vr) = ola_pitch_shift(&in_l[pos..b_end], &in_r[pos..b_end], sr, last_intervals[v]);
                let pan = pan_slots[v] * width;
                let angle = (pan + 1.0) * 0.25 * PI;
                let gl = angle.cos() * SQRT_2 * voice_gains[v];
                let gr = angle.sin() * SQRT_2 * voice_gains[v];
                let delay_s = (((4 + v * 3) as f32) * 0.001 * sr) as usize;
                for i in 0..blen {
                    let src_i = i.saturating_sub(delay_s);
                    let mv = 0.5 * (vl[src_i] + vr[src_i]);
                    blk_l[i] += mv * gl;
                    blk_r[i] += mv * gr;
                }
            }

            for i in 0..blen {
                let w = if n <= block_len {
                    1.0
                } else {
                    0.5 * (1.0 - (TAU * i as f32 / blen.max(2) as f32).cos())
                };
                acc_l[pos + i] += blk_l[i] * w;
                acc_r[pos + i] += blk_r[i] * w;
                acc_w[pos + i] += w;
            }

            if b_end >= n {
                break;
            }
            pos += hop;
        }

        for i in 0..n {
            if acc_w[i] > 1e-4 {
                choir_l[i] = acc_l[i] / acc_w[i];
                choir_r[i] = acc_r[i] / acc_w[i];
            }
        }
    } else {
        for v in 0..voice_count {
            let (vl, vr) = ola_pitch_shift(in_l, in_r, sr, fallback_intervals[v]);
            let pan = pan_slots[v] * width;
            let angle = (pan + 1.0) * 0.25 * PI;
            let gl = angle.cos() * SQRT_2 * voice_gains[v];
            let gr = angle.sin() * SQRT_2 * voice_gains[v];
            let delay_s = (((4 + v * 3) as f32) * 0.001 * sr) as usize;
            for i in 0..n {
                let src_i = i.saturating_sub(delay_s);
                let mono_v = 0.5 * (vl[src_i] + vr[src_i]);
                choir_l[i] += mono_v * gl;
                choir_r[i] += mono_v * gr;
            }
        }
    }

    let norm = 1.0 / (voice_count as f32).sqrt();
    let mut hp_l = Biquad::highpass(sr, 180.0, 0.707);
    let mut hp_r = Biquad::highpass(sr, 180.0, 0.707);
    let lp_fc = 2400.0 + params.tone.clamp(0.0, 1.0) * 14000.0;
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    for i in 0..n {
        let cl = lp_l.process(hp_l.process(choir_l[i] * norm));
        let cr = lp_r.process(hp_r.process(choir_r[i] * norm));
        wet_l[i] = in_l[i] * 0.78 + cl * 0.92;
        wet_r[i] = in_r[i] * 0.78 + cr * 0.92;
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }
    let tail_len = ((1.1 + rev_amt * 1.8) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let room = 0.72 + rev_amt * 0.22;
    let damp = 0.26;
    let rev_gain = rev_amt * 0.90;
    for i in 0..n {
        let (rl, rr) = rev.process(choir_l[i] * norm, choir_r[i] * norm, room, damp);
        wet_l[i] += rl * rev_gain;
        wet_r[i] += rr * rev_gain;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rl * rev_gain;
        tail_r[i] = rr * rev_gain;
    }
    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_glitch_v1(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let slice_len =
        ((params.rate.duration_secs(bpm) * sr as f64).round() as usize).clamp(64, n.max(64));
    let gate_len = ((slice_len as f32) * params.duty.clamp(0.10, 0.98))
        .round()
        .max(16.0) as usize;
    let micro_fade = (slice_len / 12).clamp(8, ((0.004 * sr) as usize).max(16));
    let cutoff = 1200.0 + params.tone * 14800.0;
    let mut lp_l = Biquad::lowpass(sr, cutoff, 0.707);
    let mut lp_r = Biquad::lowpass(sr, cutoff, 0.707);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let total_repeats = (n / slice_len).max(1) as f32;

    for i in 0..n {
        let rep_idx = (i / slice_len) as f32;
        let pos_in_slice = i % slice_len;
        let decay = 1.0 - (params.depth * 0.55) * (rep_idx / total_repeats).min(1.0);
        let (sl, sr_s) = if pos_in_slice < gate_len {
            let src_i = pos_in_slice.min(n - 1);
            let env = crossfade_gain(pos_in_slice, gate_len, micro_fade);
            (in_l[src_i] * env * decay, in_r[src_i] * env * decay)
        } else {
            (0.0, 0.0)
        };
        wet_l[i] = lp_l.process(sl);
        wet_r[i] = lp_r.process(sr_s);
    }
    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_formant(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let shift = params.formant_semitones.clamp(-12.0, 12.0);
    let (mut wet_l, mut wet_r) = cepstral_formant_shift(in_l, in_r, sr, shift);

    let shelf_db = -3.5 + params.tone.clamp(0.0, 1.0) * 7.5;
    let mut hs_l = Biquad::high_shelf(sr, 3000.0, shelf_db, 0.85);
    let mut hs_r = Biquad::high_shelf(sr, 3000.0, shelf_db, 0.85);
    for i in 0..n {
        wet_l[i] = hs_l.process(wet_l[i]);
        wet_r[i] = hs_r.process(wet_r[i]);
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.0 + rev_amt * 1.6) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let damp = 0.25 + (1.0 - params.tone.clamp(0.0, 1.0)) * 0.45;
    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], 0.66, damp);
        wet_l[i] = wet_l[i] * (1.0 - rev_amt * 0.22) + rl * rev_amt * 0.85;
        wet_r[i] = wet_r[i] * (1.0 - rev_amt * 0.22) + rr * rev_amt * 0.85;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, 0.66, damp);
        tail_l[i] = rl * rev_amt * 0.85;
        tail_r[i] = rr * rev_amt * 0.85;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_shimmer(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    let size = params.reverb.clamp(0.0, 1.0);
    let shimmer_fb = params.feedback.clamp(0.0, 0.92);
    let semis = params.pitch_semitones.clamp(-12.0, 12.0);
    let tone = params.tone.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);

    let tail_secs = (1.8 + size as f64 * 2.8 + shimmer_fb as f64 * 1.0).min(5.0);
    let tail_len = (tail_secs * sr as f64).round() as usize;
    let total = n + tail_len;

    let mut rev1 = StereoReverb::new(sr);
    let mut hp1_l = Biquad::highpass(sr, 260.0, 0.707);
    let mut hp1_r = Biquad::highpass(sr, 260.0, 0.707);
    let lp_fc = 1800.0 * (9.5_f32).powf(tone);
    let mut lp1_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp1_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let room = 0.76 + size * 0.22;
    let damp = 0.14 + (1.0 - tone) * 0.48;

    let mut base_l = vec![0.0_f32; total];
    let mut base_r = vec![0.0_f32; total];
    for i in 0..total {
        let (il, ir) = if i < n { (in_l[i], in_r[i]) } else { (0.0, 0.0) };
        let (rl, rr) = rev1.process(il, ir, room, damp);
        base_l[i] = lp1_l.process(hp1_l.process(rl));
        base_r[i] = lp1_r.process(hp1_r.process(rr));
    }

    let (shim1_l, shim1_r) = ola_pitch_shift(&base_l, &base_r, sr, semis);
    let mut rev2 = StereoReverb::new(sr);
    let mut hp2_l = Biquad::highpass(sr, 360.0, 0.707);
    let mut hp2_r = Biquad::highpass(sr, 360.0, 0.707);

    let mut layer1_l = vec![0.0_f32; total];
    let mut layer1_r = vec![0.0_f32; total];
    for i in 0..total {
        let (rl, rr) = rev2.process(shim1_l[i], shim1_r[i], (room + 0.04).min(0.99), damp * 0.85);
        layer1_l[i] = hp2_l.process(rl);
        layer1_r[i] = hp2_r.process(rr);
    }

    let mut acc_l = vec![0.0_f32; total];
    let mut acc_r = vec![0.0_f32; total];
    let fb_gain = 0.35 + shimmer_fb * 0.95;

    if shimmer_fb > 0.35 {
        let (shim2_l, shim2_r) = ola_pitch_shift(&layer1_l, &layer1_r, sr, semis);
        let mut rev3 = StereoReverb::new(sr);
        let fb2 = (shimmer_fb - 0.35) * 0.95;
        for i in 0..total {
            let (r2l, r2r) = rev3.process(shim2_l[i], shim2_r[i], (room + 0.06).min(0.99), damp * 0.75);
            acc_l[i] = base_l[i] * 0.78 + layer1_l[i] * fb_gain + r2l * fb2;
            acc_r[i] = base_r[i] * 0.78 + layer1_r[i] * fb_gain + r2r * fb2;
        }
    } else {
        for i in 0..total {
            acc_l[i] = base_l[i] * 0.82 + layer1_l[i] * fb_gain;
            acc_r[i] = base_r[i] * 0.82 + layer1_r[i] * fb_gain;
        }
    }

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];

    for i in 0..total {
        let mid = 0.5 * (acc_l[i] + acc_r[i]);
        let side = 0.5 * (acc_l[i] - acc_r[i]) * (0.4 + width * 1.2);
        let l = mid + side;
        let r = mid - side;
        if i < n {
            wet_l[i] = in_l[i] * 0.45 + l * 0.95;
            wet_r[i] = in_r[i] * 0.45 + r * 0.95;
        } else {
            tail_l[i - n] = l * 0.95;
            tail_r[i - n] = r * 0.95;
        }
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_freeze(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    seed: u64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let fft_size: usize = 2048;
    let half = fft_size / 2;
    let hop = fft_size / 4;
    if n < 32 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let size = params.reverb.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);
    let drift = params.depth.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);

    let tail_len = ((0.8 + size * 3.0) * sr) as usize;
    let total = n + tail_len;

    let mut best_pos = 0usize;
    if n > fft_size {
        let mut best_rms = -1.0_f32;
        let mut p = n / 6;
        let limit = n - fft_size;
        let step = (fft_size / 4).max(128);
        while p <= limit {
            let mut sum = 0.0_f32;
            for k in (0..fft_size).step_by(4) {
                let m = 0.5 * (in_l[p + k] + in_r[p + k]);
                sum += m * m;
            }
            if sum > best_rms {
                best_rms = sum;
                best_pos = p;
            }
            p += step;
        }
    }

    let mut hann = vec![0.0_f32; fft_size];
    for i in 0..fft_size {
        hann[i] = 0.5 * (1.0 - (TAU * i as f32 / fft_size as f32).cos());
    }

    let mut re_l = vec![0.0_f32; fft_size];
    let mut im_l = vec![0.0_f32; fft_size];
    let mut re_r = vec![0.0_f32; fft_size];
    let mut im_r = vec![0.0_f32; fft_size];

    for k in 0..fft_size {
        let idx = best_pos + k;
        let w = hann[k];
        if idx < n {
            re_l[k] = in_l[idx] * w;
            re_r[k] = in_r[idx] * w;
        }
    }

    fft_in_place(&mut re_l, &mut im_l, false);
    fft_in_place(&mut re_r, &mut im_r, false);

    let mut mag_l = vec![0.0_f32; half + 1];
    let mut mag_r = vec![0.0_f32; half + 1];
    for k in 0..=half {
        mag_l[k] = (re_l[k] * re_l[k] + im_l[k] * im_l[k]).sqrt();
        mag_r[k] = (re_r[k] * re_r[k] + im_r[k] * im_r[k]).sqrt();
    }

    let mut rng = FastRng::new(seed ^ 0x4652_4545_5A45);
    let mut phase_l = vec![0.0_f32; half + 1];
    let mut phase_r = vec![0.0_f32; half + 1];
    for k in 0..=half {
        let base_p = rng.next_f32_unipolar() * TAU;
        phase_l[k] = base_p;
        phase_r[k] = base_p + rng.next_f32_bipolar() * PI * width;
    }

    let mut pad_l = vec![0.0_f32; total];
    let mut pad_r = vec![0.0_f32; total];
    let mut acc_w = vec![0.0_f32; total];

    let mut pos = 0usize;
    let mut frame = 0usize;
    while pos < total {
        re_l.fill(0.0);
        im_l.fill(0.0);
        re_r.fill(0.0);
        im_r.fill(0.0);

        for k in 1..half {
            let dp = (0.35 + drift * 2.4) * rng.next_f32_bipolar();
            phase_l[k] = (phase_l[k] + dp).rem_euclid(TAU);
            phase_r[k] = (phase_r[k] + dp * (1.0 - width * 0.4) + width * rng.next_f32_bipolar() * 0.5)
                .rem_euclid(TAU);
            let shimmer_lfo = 1.0 + 0.14 * drift * ((frame as f32 * 0.17 + k as f32 * 0.09).sin());
            let ml = mag_l[k] * shimmer_lfo;
            let mr = mag_r[k] * shimmer_lfo;
            let (sl, cl) = phase_l[k].sin_cos();
            let (sr_s, cr) = phase_r[k].sin_cos();
            re_l[k] = ml * cl;
            im_l[k] = ml * sl;
            re_l[fft_size - k] = ml * cl;
            im_l[fft_size - k] = -ml * sl;
            re_r[k] = mr * cr;
            im_r[k] = mr * sr_s;
            re_r[fft_size - k] = mr * cr;
            im_r[fft_size - k] = -mr * sr_s;
        }

        fft_in_place(&mut re_l, &mut im_l, true);
        fft_in_place(&mut re_r, &mut im_r, true);

        for k in 0..fft_size {
            let dst = pos + k;
            if dst < total {
                let w = hann[k];
                pad_l[dst] += re_l[k] * w;
                pad_r[dst] += re_r[k] * w;
                acc_w[dst] += w * w;
            }
        }
        pos += hop;
        frame += 1;
    }

    let hp_fc = 140.0;
    let lp_fc = 1100.0 * (14.0_f32).powf(tone);
    let mut hp_l = Biquad::highpass(sr, hp_fc, 0.707);
    let mut hp_r = Biquad::highpass(sr, hp_fc, 0.707);
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let attack_s = ((0.065 * sr) as usize).min(n / 2).max(16);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];

    for i in 0..total {
        let norm = if acc_w[i] > 1e-4 { 1.35 / acc_w[i] } else { 0.0 };
        let fl = lp_l.process(hp_l.process(pad_l[i] * norm));
        let fr = lp_r.process(hp_r.process(pad_r[i] * norm));
        let mid = 0.5 * (fl + fr);
        let side = 0.5 * (fl - fr) * (0.3 + width * 1.2);
        let sl = mid + side;
        let sr_s = mid - side;

        if i < n {
            let blend = if i < attack_s {
                let t = i as f32 / attack_s as f32;
                0.5 * (1.0 - (PI * t).cos())
            } else {
                1.0
            };
            wet_l[i] = in_l[i] * (1.0 - blend * 0.85) + sl * blend;
            wet_r[i] = in_r[i] * (1.0 - blend * 0.85) + sr_s * blend;
        } else {
            let ti = i - n;
            let u = ti as f32 / tail_len.max(1) as f32;
            let decay = (1.0 - u).powf(2.2);
            tail_l[ti] = sl * decay;
            tail_r[ti] = sr_s * decay;
        }
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn apply_riser_lead_in(
    out_l: &mut [f32],
    out_r: &mut [f32],
    touched: &mut [bool],
    start: usize,
    end: usize,
    sr: f32,
    params: &EffectParams,
    reg_gain: f32,
) {
    let total_len = out_l.len().min(out_r.len());
    if end <= start + 16 || end > total_len || start < 32 {
        return;
    }

    let reg_len = end - start;
    let grab_len = reg_len.min(((0.75 * sr) as usize).max(64));
    let onset_off =
        find_stutter_slice_offset(&out_l[start..end], &out_r[start..end], grab_len.min(reg_len));
    let src_start = start + onset_off;
    let src_end = (src_start + grab_len).min(end);
    let src_n = src_end.saturating_sub(src_start);
    if src_n < 16 {
        return;
    }

    let size = params.reverb.clamp(0.0, 1.0);
    let climb_semi = params.pitch_semitones.clamp(0.0, 12.0) as f64;
    let tone = params.tone.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);
    let level = params.mix.clamp(0.0, 1.0) * 1.25 * reg_gain;

    let riser_sec = 0.65 + (size as f64) * 3.10;
    let riser_len = (riser_sec * sr as f64).round() as usize;
    if riser_len < 32 {
        return;
    }

    let mut speeds = vec![1.0_f64; riser_len];
    let mut total_advance = 0.0_f64;
    let inv_n = 1.0 / (riser_len.saturating_sub(1).max(1) as f64);
    for i in 0..riser_len {
        let t = (i as f64) * inv_n;
        let semi_now = climb_semi * t.powf(1.55);
        let spd = 2.0_f64.powf(semi_now / 12.0);
        speeds[i] = spd;
        total_advance += spd;
    }

    let raw_tail_len = (total_advance.ceil() as usize).max(riser_len) + 64;
    let work_len = src_n + raw_tail_len;

    let fade = ((0.012 * sr) as usize).min(src_n / 4).max(8);
    let mut rev_in_l = vec![0.0_f32; src_n];
    let mut rev_in_r = vec![0.0_f32; src_n];
    for i in 0..src_n {
        let env = crossfade_gain(i, src_n, fade);
        let idx = src_end - 1 - i;
        rev_in_l[i] = out_l[idx] * env;
        rev_in_r[i] = out_r[idx] * env;
    }

    let mut reverb = StereoReverb::new(sr);
    let room = 0.84 + size * 0.14;
    let damp = 0.12 + (1.0 - tone) * 0.36;

    let mut verb_l = vec![0.0_f32; work_len];
    let mut verb_r = vec![0.0_f32; work_len];
    for i in 0..work_len {
        let (il, ir) = if i < src_n {
            (rev_in_l[i], rev_in_r[i])
        } else {
            (0.0, 0.0)
        };
        let (rl, rr) = reverb.process(il, ir, room, damp);
        verb_l[i] = rl;
        verb_r[i] = rr;
    }

    let tail_slice_start = src_n.min(work_len.saturating_sub(1));
    let avail_raw = work_len.saturating_sub(tail_slice_start);
    if avail_raw < 32 {
        return;
    }

    let mut swell_l = vec![0.0_f32; avail_raw];
    let mut swell_r = vec![0.0_f32; avail_raw];
    for i in 0..avail_raw {
        let src_i = tail_slice_start + (avail_raw - 1 - i);
        swell_l[i] = verb_l[src_i];
        swell_r[i] = verb_r[src_i];
    }

    let mut peak_val = 1e-4_f32;
    let check_start = avail_raw.saturating_sub((0.35 * sr) as usize);
    for i in check_start..avail_raw {
        peak_val = peak_val.max(swell_l[i].abs()).max(swell_r[i].abs());
    }
    let auto_gain = (0.72 / peak_val).clamp(0.5, 4.5);

    let mut hp_l = Biquad::highpass(sr, 220.0, 0.75);
    let mut hp_r = Biquad::highpass(sr, 220.0, 0.75);
    let mut lp_l = Biquad::lowpass(sr, 600.0, 1.15);
    let mut lp_r = Biquad::lowpass(sr, 600.0, 1.15);

    let mut read_pos = ((avail_raw.saturating_sub(1)) as f64 - total_advance).max(0.0);
    let end_fade_out = ((0.010 * sr) as usize).clamp(16, riser_len / 8);
    let start_fade_in = ((0.060 * sr) as usize).clamp(32, riser_len / 3);
    let write_origin = start as isize - riser_len as isize;

    for i in 0..riser_len {
        let t = (i as f32) * (inv_n as f32);
        let sl_raw = read_interpolated(&swell_l, read_pos) * auto_gain;
        let sr_raw = read_interpolated(&swell_r, read_pos) * auto_gain;
        read_pos += speeds[i];

        if i % 16 == 0 {
            let max_fc = 2400.0 + tone * 14500.0;
            let fc = 360.0 + (max_fc - 360.0) * t.powf(1.8);
            let q = 0.85 + t * 1.15 * tone;
            lp_l.set_lowpass(sr, fc, q);
            lp_r.set_lowpass(sr, fc, q);
            let hp_fc = 180.0 + t * 340.0;
            hp_l.set_highpass(sr, hp_fc, 0.75);
            hp_r.set_highpass(sr, hp_fc, 0.75);
        }

        let fl = lp_l.process(hp_l.process(sl_raw));
        let fr = lp_r.process(hp_r.process(sr_raw));

        let cur_width = 0.25 + width * 1.35 * t;
        let mid = 0.5 * (fl + fr);
        let side = 0.5 * (fl - fr) * cur_width;
        let l = mid + side;
        let r = mid - side;

        let mut env = 0.12 + 0.88 * t.powf(1.85);
        if i < start_fade_in {
            let u = i as f32 / start_fade_in as f32;
            env *= 0.5 * (1.0 - (PI * u).cos());
        }
        if i + end_fade_out >= riser_len {
            let rem = riser_len.saturating_sub(1).saturating_sub(i);
            let u = rem as f32 / end_fade_out as f32;
            env *= 0.5 * (1.0 - (PI * u).cos());
        }

        let dst = write_origin + i as isize;
        if dst < 0 {
            continue;
        }
        let dst_u = dst as usize;
        if dst_u >= total_len {
            break;
        }
        out_l[dst_u] += l * env * level;
        out_r[dst_u] += r * env * level;
        touched[dst_u] = true;
    }
}

fn render_riser(in_l: &[f32], in_r: &[f32], sr: f32, params: &EffectParams) -> RegionWetResult {
    let n = in_l.len();
    if n < 32 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let size = params.reverb.clamp(0.0, 1.0);
    let climb_semi = params.pitch_semitones.clamp(0.0, 12.0) as f64;
    let tone = params.tone.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);

    let mut speeds = vec![1.0_f64; n];
    let mut total_advance = 0.0_f64;
    let inv_n = 1.0 / (n.saturating_sub(1).max(1) as f64);
    for i in 0..n {
        let t = (i as f64) * inv_n;
        let spd = 2.0_f64.powf((climb_semi * t.powf(1.55)) / 12.0);
        speeds[i] = spd;
        total_advance += spd;
    }

    let grab_n = n.min(((0.85 * sr) as usize).max(64));
    let onset_off = find_stutter_slice_offset(in_l, in_r, grab_n);
    let src_end = (onset_off + grab_n).min(n);
    let src_n = src_end.saturating_sub(onset_off).max(16);

    let raw_tail_len = (total_advance.ceil() as usize).max(n) + 64;
    let work_len = src_n + raw_tail_len;

    let fade = ((0.012 * sr) as usize).min(src_n / 4).max(8);
    let mut rev_in_l = vec![0.0_f32; src_n];
    let mut rev_in_r = vec![0.0_f32; src_n];
    for i in 0..src_n {
        let env = crossfade_gain(i, src_n, fade);
        let idx = src_end - 1 - i;
        rev_in_l[i] = in_l[idx] * env;
        rev_in_r[i] = in_r[idx] * env;
    }

    let mut reverb = StereoReverb::new(sr);
    let room = 0.84 + size * 0.14;
    let damp = 0.12 + (1.0 - tone) * 0.36;

    let mut verb_l = vec![0.0_f32; work_len];
    let mut verb_r = vec![0.0_f32; work_len];
    for i in 0..work_len {
        let (il, ir) = if i < src_n { (rev_in_l[i], rev_in_r[i]) } else { (0.0, 0.0) };
        let (rl, rr) = reverb.process(il, ir, room, damp);
        verb_l[i] = rl;
        verb_r[i] = rr;
    }

    let tail_slice_start = src_n.min(work_len.saturating_sub(1));
    let avail_raw = work_len.saturating_sub(tail_slice_start).max(1);
    let mut swell_l = vec![0.0_f32; avail_raw];
    let mut swell_r = vec![0.0_f32; avail_raw];
    for i in 0..avail_raw {
        let src_i = tail_slice_start + (avail_raw - 1 - i);
        swell_l[i] = verb_l[src_i];
        swell_r[i] = verb_r[src_i];
    }

    let mut peak_val = 1e-4_f32;
    let check_start = avail_raw.saturating_sub((0.35 * sr) as usize);
    for i in check_start..avail_raw {
        peak_val = peak_val.max(swell_l[i].abs()).max(swell_r[i].abs());
    }
    let auto_gain = (0.78 / peak_val).clamp(0.5, 4.5);

    let mut hp_l = Biquad::highpass(sr, 200.0, 0.75);
    let mut hp_r = Biquad::highpass(sr, 200.0, 0.75);
    let mut lp_l = Biquad::lowpass(sr, 600.0, 1.15);
    let mut lp_r = Biquad::lowpass(sr, 600.0, 1.15);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut read_pos = ((avail_raw.saturating_sub(1)) as f64 - total_advance).max(0.0);

    for i in 0..n {
        let t = (i as f32) * (inv_n as f32);
        let sl_raw = read_interpolated(&swell_l, read_pos) * auto_gain;
        let sr_raw = read_interpolated(&swell_r, read_pos) * auto_gain;
        read_pos += speeds[i];

        if i % 16 == 0 {
            let max_fc = 2400.0 + tone * 14500.0;
            let fc = 360.0 + (max_fc - 360.0) * t.powf(1.8);
            let q = 0.85 + t * 1.15 * tone;
            lp_l.set_lowpass(sr, fc, q);
            lp_r.set_lowpass(sr, fc, q);
            hp_l.set_highpass(sr, 180.0 + t * 320.0, 0.75);
            hp_r.set_highpass(sr, 180.0 + t * 320.0, 0.75);
        }

        let fl = lp_l.process(hp_l.process(sl_raw));
        let fr = lp_r.process(hp_r.process(sr_raw));
        let cur_width = 0.25 + width * 1.35 * t;
        let mid = 0.5 * (fl + fr);
        let side = 0.5 * (fl - fr) * cur_width;
        let env = 0.14 + 0.86 * t.powf(1.85);
        wet_l[i] = (mid + side) * env;
        wet_r[i] = (mid - side) * env;
    }

    let tail_len = ((0.6 + size * 1.5) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut out_rev = StereoReverb::new(sr);
    let feed_start = n.saturating_sub((0.18 * sr) as usize);
    for i in feed_start..n {
        let _ = out_rev.process(wet_l[i], wet_r[i], 0.78, 0.24);
    }
    for i in 0..tail_len {
        let (rl, rr) = out_rev.process(0.0, 0.0, 0.78, 0.24);
        tail_l[i] = rl * 0.85;
        tail_r[i] = rr * 0.85;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_spinback(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let drive = params.drive.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let lp_fc = 1600.0 + tone * 14000.0;
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.85);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.85);
    let mut hp_l = Biquad::highpass(sr, 120.0, 0.707);
    let mut hp_r = Biquad::highpass(sr, 120.0, 0.707);

    if !params.spinback_scratch {
        let max_speed = 2.2 + (drive as f64) * 5.8;
        let inv_n = 1.0 / (n.saturating_sub(1).max(1) as f64);
        let mut read_pos = (n.saturating_sub(1)) as f64;
        let n_f = n as f64;

        for i in 0..n {
            let t = (i as f64) * inv_n;
            let speed = 0.35 + (max_speed - 0.35) * (t.powf(1.85));
            let wrapped = read_pos.rem_euclid(n_f);
            let sl = read_interpolated(in_l, wrapped);
            let sr_s = read_interpolated(in_r, wrapped);
            read_pos -= speed;

            if i % 16 == 0 {
                let dyn_fc = (lp_fc * (0.45 + 0.55 * (1.0 - t as f32 * 0.45))).clamp(450.0, 17000.0);
                lp_l.set_lowpass(sr, dyn_fc, 1.05);
                lp_r.set_lowpass(sr, dyn_fc, 1.05);
            }
            let env = crossfade_gain(i, n, ((0.008 * sr) as usize).min(n / 6).max(8));
            let end_tail = if t > 0.72 {
                (1.0 - ((t - 0.72) / 0.28)).clamp(0.0, 1.0) as f32
            } else {
                1.0
            };
            wet_l[i] = lp_l.process(hp_l.process(sl)) * env * end_tail;
            wet_r[i] = lp_r.process(hp_r.process(sr_s)) * env * end_tail;
        }
    } else {
        let period = (params.rate.duration_secs(bpm) * sr as f64).max(128.0);
        let duty = params.duty.clamp(0.10, 0.95) as f64;
        let scrub_amp = (period * (0.28 + (drive as f64) * 0.55)).min((n - 1) as f64);
        let anchor = find_stutter_slice_offset(in_l, in_r, (period as usize).min(n)) as f64;
        let mut smoother = OnePole::new(sr, 1.8, 1.0);

        for i in 0..n {
            let phase = ((i as f64) % period) / period;
           let curve = if phase < 0.48 {
                let u = phase / 0.48;
                (u * std::f64::consts::PI * 0.5).sin()
            } else {
                let u = (phase - 0.48) / 0.52;
                ((1.0 - u) * std::f64::consts::PI * 0.5).sin()
            };
            let pos = (anchor + curve * scrub_amp).clamp(0.0, (n - 1) as f64);
            let sl = read_interpolated(in_l, pos);
            let sr_s = read_interpolated(in_r, pos);

            let gate_open = phase < duty * 0.45 || (phase >= 0.50 && phase < 0.50 + duty * 0.45);
            let g = smoother.process(if gate_open { 1.0 } else { 0.0 });
            wet_l[i] = lp_l.process(hp_l.process(sl * g));
            wet_r[i] = lp_r.process(hp_r.process(sr_s * g));
        }
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_granular(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    seed: u64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    if n < 32 {
        return RegionWetResult {
            wet_l: in_l.to_vec(),
            wet_r: in_r.to_vec(),
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let grain_ms = 18.0 + params.duty.clamp(0.10, 0.95) * 92.0;
    let grain_len = ((grain_ms * 0.001 * sr).round() as usize).clamp(128, (n * 2).max(256));
    let density = 2.0 + params.depth.clamp(0.0, 1.0) * 6.5;
    let hop = ((grain_len as f32) / density).round().max(32.0) as usize;
    let pitch_semi = params.pitch_semitones.clamp(-12.0, 12.0);
    let pitch_ratio = 2.0_f64.powf(pitch_semi as f64 / 12.0);
    let pitch_prob = if pitch_semi.abs() > 0.2 {
        0.22 + params.depth.clamp(0.0, 1.0) * 0.45
    } else {
        0.0
    };
    let width = params.width.clamp(0.0, 1.0);

    let mut rng = FastRng::new(seed ^ 0x4752_414E_554C);
    let mut acc_l = vec![0.0_f32; n];
    let mut acc_r = vec![0.0_f32; n];
    let mut acc_w = vec![0.0_f32; n];

    let jitter_max = ((0.14 * sr) as f64).min((n / 2) as f64);
    let mut out_pos = 0usize;
    while out_pos < n {
        let jitter = (rng.next_f32_bipolar() as f64) * jitter_max;
        let src_base = ((out_pos as f64) + jitter).clamp(0.0, (n.saturating_sub(1)) as f64);
        let rate = if rng.next_f32_unipolar() < pitch_prob {
            pitch_ratio
        } else {
            1.0 + (rng.next_f32_bipolar() as f64) * 0.012
        };

        let pan = rng.next_f32_bipolar() * width;
        let angle = (pan + 1.0) * 0.25 * PI;
        let gl = angle.cos() * SQRT_2;
        let gr = angle.sin() * SQRT_2;

        for k in 0..grain_len {
            let dst = out_pos + k;
            if dst >= n {
                break;
            }
            let w = 0.5 * (1.0 - (TAU * k as f32 / grain_len as f32).cos());
            let sp = (src_base + (k as f64) * rate).rem_euclid(n as f64);
            let sl = read_interpolated(in_l, sp);
            let sr_s = read_interpolated(in_r, sp);
            let mono = 0.5 * (sl + sr_s);
            acc_l[dst] += (sl * 0.4 + mono * 0.6) * w * gl;
            acc_r[dst] += (sr_s * 0.4 + mono * 0.6) * w * gr;
            acc_w[dst] += w;
        }
        out_pos += hop;
    }

    let lp_fc = 1400.0 * (12.0_f32).powf(params.tone.clamp(0.0, 1.0));
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    for i in 0..n {
        let norm = if acc_w[i] > 1e-4 {
            1.0 / acc_w[i].sqrt().max(0.65)
        } else {
            0.0
        };
        wet_l[i] = lp_l.process(acc_l[i] * norm);
        wet_r[i] = lp_r.process(acc_r[i] * norm);
    }

    let rev_amt = params.reverb.clamp(0.0, 1.0);
    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.1 + rev_amt * 1.9) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let room = 0.74 + rev_amt * 0.22;
    let damp = 0.22 + (1.0 - params.tone.clamp(0.0, 1.0)) * 0.40;
    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], room, damp);
        wet_l[i] = wet_l[i] * (1.0 - rev_amt * 0.24) + rl * rev_amt * 0.95;
        wet_r[i] = wet_r[i] * (1.0 - rev_amt * 0.24) + rr * rev_amt * 0.95;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rl * rev_amt * 0.95;
        tail_r[i] = rr * rev_amt * 0.95;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_orbit(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    start_sample: usize,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let period_samples = (params.rate.duration_secs(bpm) * sr as f64).max(64.0);
    let depth = params.depth.clamp(0.0, 1.0);
    let spatial_3d = params.width.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);
    let rev_amt = params.reverb.clamp(0.0, 1.0);

    let max_fc = 4500.0 + tone * 13500.0;
    let mut lp_l = Biquad::lowpass(sr, max_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, max_fc, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    for i in 0..n {
        let abs_s = (start_sample + i) as f64;
        let phase = ((abs_s % period_samples) / period_samples) as f32;
        let theta = TAU * phase;
        let pan = theta.sin() * depth;
        let back_amt = ((-theta.cos()).max(0.0)) * spatial_3d;

        if i % 16 == 0 {
            let fc = (max_fc * (1.0 - back_amt * 0.72)).clamp(900.0, 18000.0);
            lp_l.set_lowpass(sr, fc, 0.707);
            lp_r.set_lowpass(sr, fc, 0.707);
        }

        let mono = 0.5 * (in_l[i] + in_r[i]);
        let src_l = lp_l.process(in_l[i] * (1.0 - depth * 0.5) + mono * (depth * 0.5));
        let src_r = lp_r.process(in_r[i] * (1.0 - depth * 0.5) + mono * (depth * 0.5));

        let angle = (pan + 1.0) * 0.25 * PI;
        let gl = angle.cos() * SQRT_2;
        let gr = angle.sin() * SQRT_2;
        let dist_att = 1.0 - back_amt * 0.26;

        wet_l[i] = src_l * gl * dist_att;
        wet_r[i] = src_r * gr * dist_att;
    }

    if rev_amt <= 0.01 {
        return RegionWetResult {
            wet_l,
            wet_r,
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: false,
        };
    }

    let tail_len = ((1.0 + rev_amt * 1.6) * sr) as usize;
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];
    let mut rev = StereoReverb::new(sr);
    let room = 0.68 + rev_amt * 0.24;
    let damp = 0.30 + (1.0 - tone) * 0.35;
    for i in 0..n {
        let (rl, rr) = rev.process(wet_l[i], wet_r[i], room, damp);
        wet_l[i] = wet_l[i] * (1.0 - rev_amt * 0.20) + rl * rev_amt * 0.85;
        wet_r[i] = wet_r[i] * (1.0 - rev_amt * 0.20) + rr * rev_amt * 0.85;
    }
    for i in 0..tail_len {
        let (rl, rr) = rev.process(0.0, 0.0, room, damp);
        tail_l[i] = rl * rev_amt * 0.85;
        tail_r[i] = rr * rev_amt * 0.85;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: false,
    }
}

fn render_flanger(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    start_sample: usize,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let period_samples = (params.rate.duration_secs(bpm) * sr as f64).max(64.0);
    let depth = params.depth.clamp(0.0, 1.0);
    let fb = params.feedback.clamp(0.0, 0.90) * 0.84;
    let width = params.width.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);

    let max_delay = ((0.025 * sr) as usize).max(128);
    let mut dl_l = FractionalDelay::new(max_delay);
    let mut dl_r = FractionalDelay::new(max_delay);

    let lp_fc = 1600.0 * (10.5_f32).powf(tone);
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut fb_l = 0.0_f32;
    let mut fb_r = 0.0_f32;

    let min_ms = 0.45_f32;
    let sweep_ms = 0.8 + depth * 6.4;
    let phase_off = width * PI;

    for i in 0..n {
        let abs_s = (start_sample + i) as f64;
        let phase = ((abs_s % period_samples) / period_samples) as f32;
        let lfo_l = 0.5 * (1.0 + (TAU * phase).sin());
        let lfo_r = 0.5 * (1.0 + (TAU * phase + phase_off).sin());

        let d_l = ((min_ms + lfo_l * sweep_ms) * 0.001 * sr).max(1.5);
        let d_r = ((min_ms + lfo_r * sweep_ms) * 0.001 * sr).max(1.5);

        dl_l.push(in_l[i] + fb_l * fb);
        dl_r.push(in_r[i] + fb_r * fb);

        let tap_l = lp_l.process(dl_l.read_cubic(d_l));
        let tap_r = lp_r.process(dl_r.read_cubic(d_r));
        fb_l = tap_l.clamp(-1.5, 1.5);
        fb_r = tap_r.clamp(-1.5, 1.5);

        wet_l[i] = in_l[i] * 0.65 + tap_l * 0.65;
        wet_r[i] = in_r[i] * 0.65 + tap_r * 0.65;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_delay(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    if n < 16 {
        return RegionWetResult {
            wet_l: vec![0.0_f32; n],
            wet_r: vec![0.0_f32; n],
            tail_l: Vec::new(),
            tail_r: Vec::new(),
            additive_in_region: true,
        };
    }

    let delay_s = params.rate.duration_secs(bpm);
    let base_delay = (delay_s * sr as f64).round().clamp(32.0, (sr * 2.5) as f64) as f32;
    let width = params.width.clamp(0.0, 1.0);
    // Subtle stereo offset when width > 0 for spacious studio echoes
    let stereo_offset = 1.0 - width * 0.14;
    let delay_samples_l = base_delay;
    let delay_samples_r = (base_delay * stereo_offset).max(32.0);

    let max_d = (delay_samples_l.max(delay_samples_r) as usize) + 64;
    let mut dl_l = FractionalDelay::new(max_d);
    let mut dl_r = FractionalDelay::new(max_d);

    let tone = params.tone.clamp(0.0, 1.0);
    let lp_freq = 900.0 * (15.5_f32).powf(tone);
    let hp_freq = 120.0 + (1.0 - tone) * 140.0;
    let mut lp_l = Biquad::lowpass(sr, lp_freq, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_freq, 0.707);
    let mut hp_l = Biquad::highpass(sr, hp_freq, 0.707);
    let mut hp_r = Biquad::highpass(sr, hp_freq, 0.707);

    let fb = params.feedback.clamp(0.0, 0.90);
    let duck_amt = params.depth.clamp(0.0, 1.0);
    let mut env_follow = OnePole::new(sr, 32.0, 0.0);

    let tail_secs = if fb < 0.05 {
        (delay_s * 1.5).max(0.45)
    } else {
        let echoes = (-5.5 / (fb as f64).ln()).clamp(1.5, 16.0);
        (delay_s * echoes).clamp(0.45, 5.0)
    };
    let tail_len = (tail_secs * sr as f64).round() as usize;

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let mut tail_l = vec![0.0_f32; tail_len];
    let mut tail_r = vec![0.0_f32; tail_len];

    let in_fade = ((0.006 * sr) as usize).min(n / 4).max(4);
    let cross = width * 0.55;

    for i in 0..(n + tail_len) {
        let (x_l, x_r) = if i < n {
            let env = crossfade_gain(i, n, in_fade);
            (in_l[i] * env, in_r[i] * env)
        } else {
            (0.0, 0.0)
        };

        let dry_peak = x_l.abs().max(x_r.abs());
        let dry_env = env_follow.process(dry_peak);
        let duck_gain = if duck_amt > 0.01 {
            let reduction = (dry_env * 4.5 * duck_amt).clamp(0.0, 0.82);
            1.0 - reduction
        } else {
            1.0
        };

        let tap_l = dl_l.read_cubic(delay_samples_l);
        let tap_r = dl_r.read_cubic(delay_samples_r);

        let filt_l = soft_clip(hp_l.process(lp_l.process(tap_l)) * 1.04) * 0.96;
        let filt_r = soft_clip(hp_r.process(lp_r.process(tap_r)) * 1.04) * 0.96;

        let fb_l = filt_l * (1.0 - cross) + filt_r * cross;
        let fb_r = filt_r * (1.0 - cross) + filt_l * cross;

        dl_l.push(x_l + fb_l * fb);
        dl_r.push(x_r + fb_r * fb);

        let out_l = filt_l * duck_gain;
        let out_r = filt_r * duck_gain;

        if i < n {
            wet_l[i] = out_l;
            wet_r[i] = out_r;
        } else {
            let ti = i - n;
            tail_l[ti] = out_l;
            tail_r[ti] = out_r;
        }
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l,
        tail_r,
        additive_in_region: true,
    }
}

fn render_chorus(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    start_sample: usize,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let period_samples = (params.rate.duration_secs(bpm) * 2.0 * sr as f64).max(128.0);
    let depth = params.depth.clamp(0.0, 1.0);
    let width = params.width.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);

    let max_delay = ((0.045 * sr) as usize).max(256);
    let mut dl_l = FractionalDelay::new(max_delay);
    let mut dl_r = FractionalDelay::new(max_delay);

    let lp_fc = 2200.0 * (8.5_f32).powf(tone);
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];

    let base_ms: [f32; 3] = [8.5, 14.0, 20.5];
    let mod_ms = 1.5 + depth * 7.5;
    let phase_offsets: [f32; 3] = [0.0, TAU / 3.0, 2.0 * TAU / 3.0];

    for i in 0..n {
        dl_l.push(in_l[i]);
        dl_r.push(in_r[i]);

        let abs_s = (start_sample + i) as f64;
        let phase = ((abs_s % period_samples) / period_samples) as f32 * TAU;

        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;

        for v in 0..3 {
            let lfo_l = 0.5 * (1.0 + (phase + phase_offsets[v]).sin());
            let lfo_r = 0.5 * (1.0 + (phase + phase_offsets[v] + width * 1.85).sin());
            let d_l = ((base_ms[v] + lfo_l * mod_ms) * 0.001 * sr).clamp(2.0, (max_delay - 4) as f32);
            let d_r = ((base_ms[v] + lfo_r * mod_ms) * 0.001 * sr).clamp(2.0, (max_delay - 4) as f32);
            let tap_l = dl_l.read_cubic(d_l);
            let tap_r = dl_r.read_cubic(d_r);
            if v == 1 {
                sum_l += tap_l * (1.0 - width * 0.35) + tap_r * (width * 0.35);
                sum_r += tap_r * (1.0 - width * 0.35) + tap_l * (width * 0.35);
            } else {
                sum_l += tap_l;
                sum_r += tap_r;
            }
        }

        let ens_l = lp_l.process(sum_l * 0.36);
        let ens_r = lp_r.process(sum_r * 0.36);

        wet_l[i] = in_l[i] * 0.52 + ens_l * 0.78;
        wet_r[i] = in_r[i] * 0.52 + ens_r * 0.78;
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

fn render_tremolo(
    in_l: &[f32],
    in_r: &[f32],
    sr: f32,
    bpm: f64,
    start_sample: usize,
    params: &EffectParams,
) -> RegionWetResult {
    let n = in_l.len();
    let period_samples = (params.rate.duration_secs(bpm) * sr as f64).max(32.0);
    let depth = params.depth.clamp(0.0, 1.0);
    let shape = params.duty.clamp(0.10, 0.95);
    let width = params.width.clamp(0.0, 1.0);
    let tone = params.tone.clamp(0.0, 1.0);

    let lp_fc = 2400.0 * (8.0_f32).powf(tone);
    let mut lp_l = Biquad::lowpass(sr, lp_fc, 0.707);
    let mut lp_r = Biquad::lowpass(sr, lp_fc, 0.707);

    let mut wet_l = vec![0.0_f32; n];
    let mut wet_r = vec![0.0_f32; n];
    let phase_off = width * PI;
    // Lower shape -> sharper square-like pulse; higher shape -> smooth sine
    let sharpness = (1.0 + (1.0 - shape) * 5.0).clamp(1.0, 6.0);

    for i in 0..n {
        let abs_s = (start_sample + i) as f64;
        let p = ((abs_s % period_samples) / period_samples) as f32;
        let s_l = (TAU * p).sin();
        let s_r = (TAU * p + phase_off).sin();

        let env_l = 0.5 + 0.5 * (s_l * sharpness).tanh();
        let env_r = 0.5 + 0.5 * (s_r * sharpness).tanh();

        let g_l = 1.0 - depth * (1.0 - env_l);
        let g_r = 1.0 - depth * (1.0 - env_r);

        wet_l[i] = lp_l.process(in_l[i] * g_l);
        wet_r[i] = lp_r.process(in_r[i] * g_r);
    }

    RegionWetResult {
        wet_l,
        wet_r,
        tail_l: Vec::new(),
        tail_r: Vec::new(),
        additive_in_region: false,
    }
}

pub fn render_effect_stems(
    source: &AudioClip,
    regions: &[EffectRegion],
    bpm: f64,
) -> Vec<(String, RenderedBuffers)> {
    let full = render_timeline(source, regions, bpm);
    let total_len = full.left.len().min(full.right.len());
    let sr = full.sample_rate;
    if total_len == 0 {
        return Vec::new();
    }
    let mut stems: Vec<(String, RenderedBuffers)> = Vec::new();
    stems.push(("00_Full_Mix".to_string(), full));

    let mut dry_l = vec![0.0_f32; total_len];
    let mut dry_r = vec![0.0_f32; total_len];
    let copy_n = source.len().min(total_len);
    dry_l[..copy_n].copy_from_slice(&source.left[..copy_n]);
    dry_r[..copy_n].copy_from_slice(&source.right[..copy_n]);
    stems.push((
        "01_Dry_Vocal".to_string(),
        RenderedBuffers {
            left: dry_l.clone(),
            right: dry_r.clone(),
            sample_rate: sr,
        },
    ));

    let mut stem_idx = 2usize;
    for eff in EffectType::ALL {
        let eff_regions: Vec<EffectRegion> = regions
            .iter()
            .filter(|r| !r.bypassed && r.effect == eff)
            .cloned()
            .collect();
        if eff_regions.is_empty() {
            continue;
        }
        let is_pure_delta = matches!(eff, EffectType::Throw | EffectType::Delay | EffectType::BackVerb)
            || (eff == EffectType::Stutter && eff_regions.iter().all(|r| r.params.stutter_lead_in))
            || (eff == EffectType::Riser && eff_regions.iter().all(|r| r.params.riser_lead_in));

        let solo_eff = render_timeline_internal(source, &eff_regions, bpm, !is_pure_delta);
        let mut stem_l = vec![0.0_f32; total_len];
        let mut stem_r = vec![0.0_f32; total_len];

        if is_pure_delta {
            let n = solo_eff.left.len().min(total_len);
            for i in 0..n {
                let dl = solo_eff.left[i] - dry_l[i];
                let dr = solo_eff.right[i] - dry_r[i];
                stem_l[i] = if dl.abs() > 1e-6 { soft_clip(dl) } else { 0.0 };
                stem_r[i] = if dr.abs() > 1e-6 { soft_clip(dr) } else { 0.0 };
            }
        } else {
            let mut mask = vec![false; total_len];
            let safe_bpm = bpm.clamp(40.0, 240.0);
            for r in &eff_regions {
                let pre_sec = if r.effect == EffectType::Stutter && r.params.stutter_lead_in {
                    r.params.rate.duration_secs(safe_bpm) * (r.params.repeats.clamp(1, 8) as f64)
                } else if r.effect == EffectType::Riser && r.params.riser_lead_in {
                    0.65 + (r.params.reverb.clamp(0.0, 1.0) as f64) * 3.10
                } else {
                    0.0
                };
                let s = (((r.start_sec - pre_sec).max(0.0) * sr as f64).round() as usize)
                    .min(total_len);
                let tail_s = (estimate_tail_secs(r, safe_bpm) * sr as f64).round() as usize;
                let e = (((r.end_sec.max(0.0) * sr as f64).round() as usize) + tail_s)
                    .min(total_len);
                for slot in mask.iter_mut().take(e).skip(s) {
                    *slot = true;
                }
            }
            let n = solo_eff.left.len().min(total_len);
            for i in 0..n {
                if mask[i] {
                    stem_l[i] = solo_eff.left[i];
                    stem_r[i] = solo_eff.right[i];
                }
            }
        }
        let clean_name = eff.name().replace(' ', "_");
        stems.push((
            format!("{stem_idx:02}_{clean_name}"),
            RenderedBuffers {
                left: stem_l,
                right: stem_r,
                sample_rate: sr,
            },
        ));
        stem_idx += 1;
    }
    stems
}
