use std::f32::consts::PI;

/// Direct Form II Transposed biquad filter with denormal protection.
#[derive(Debug, Clone)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for Biquad {
    fn default() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Biquad {
    pub fn lowpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set_lowpass(sample_rate, freq, q);
        f
    }

    pub fn highpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set_highpass(sample_rate, freq, q);
        f
    }

    pub fn bandpass(sample_rate: f32, freq: f32, q: f32) -> Self {
        let mut f = Self::default();
        f.set_bandpass(sample_rate, freq, q);
        f
    }

    pub fn high_shelf(sample_rate: f32, freq: f32, gain_db: f32, slope: f32) -> Self {
        let mut f = Self::default();
        f.set_high_shelf(sample_rate, freq, gain_db, slope);
        f
    }

    pub fn low_shelf(sample_rate: f32, freq: f32, gain_db: f32, slope: f32) -> Self {
        let mut f = Self::default();
        f.set_low_shelf(sample_rate, freq, gain_db, slope);
        f
    }

    pub fn set_lowpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq.clamp(20.0, sr * 0.45);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = (1.0 - cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.set_norm(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_highpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq.clamp(15.0, sr * 0.45);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.set_norm(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_bandpass(&mut self, sample_rate: f32, freq: f32, q: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq.clamp(40.0, sr * 0.45);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));

        let b0 = alpha;
        let b1 = 0.0;
        let b2 = -alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        self.set_norm(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_high_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32, slope: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq.clamp(40.0, sr * 0.45);
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.1, 2.0);
        let alpha = (sin_w0 * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        self.set_norm(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_low_shelf(&mut self, sample_rate: f32, freq: f32, gain_db: f32, slope: f32) {
        let sr = sample_rate.max(8000.0);
        let fc = freq.clamp(25.0, sr * 0.45);
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.1, 2.0);
        let alpha = (sin_w0 * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(0.0).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        self.set_norm(b0, b1, b2, a0, a1, a2);
    }

    #[inline]
    fn set_norm(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        let inv = 1.0 / a0.max(1e-12);
        self.b0 = b0 * inv;
        self.b1 = b1 * inv;
        self.b2 = b2 * inv;
        self.a1 = a1 * inv;
        self.a2 = a2 * inv;
    }

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        let mut z1 = self.b1 * x - self.a1 * y + self.z2;
        let mut z2 = self.b2 * x - self.a2 * y;
        if z1.abs() < 1e-24 {
            z1 = 0.0;
        }
        if z2.abs() < 1e-24 {
            z2 = 0.0;
        }
        self.z1 = z1;
        self.z2 = z2;
        y
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

/// Simple one-pole smoother for click-free gate/envelope transitions.
#[derive(Debug, Clone)]
pub struct OnePole {
    alpha: f32,
    state: f32,
}

impl OnePole {
    pub fn new(sample_rate: f32, time_ms: f32, initial: f32) -> Self {
        let tc = (time_ms.max(0.05) * 0.001) * sample_rate.max(8000.0);
        let alpha = (-1.0 / tc).exp();
        Self {
            alpha,
            state: initial,
        }
    }

    #[inline]
    pub fn process(&mut self, target: f32) -> f32 {
        self.state = self.alpha * self.state + (1.0 - self.alpha) * target;
        self.state
    }
}

/// Ring-buffer delay line with cubic Hermite fractional interpolation.
#[derive(Debug, Clone)]
pub struct FractionalDelay {
    buf: Vec<f32>,
    write_pos: usize,
}

impl FractionalDelay {
    pub fn new(max_delay_samples: usize) -> Self {
        let cap = (max_delay_samples + 8).next_power_of_two().max(64);
        Self {
            buf: vec![0.0; cap],
            write_pos: 0,
        }
    }

    #[inline]
    pub fn push(&mut self, sample: f32) {
        self.buf[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) & (self.buf.len() - 1);
    }

    #[inline]
    pub fn read_cubic(&self, delay_samples: f32) -> f32 {
        let len = self.buf.len();
        let mask = len - 1;
        let clamped = delay_samples.clamp(1.0, (len - 4) as f32);
        let int_delay = clamped.floor() as usize;
        let frac = clamped - int_delay as f32;

        let base = (self.write_pos + len - 1 - int_delay) & mask;
        let xm1 = self.buf[(base + 1) & mask];
        let x0 = self.buf[base];
        let x1 = self.buf[(base + len - 1) & mask];
        let x2 = self.buf[(base + len - 2) & mask];

        hermite4(frac, xm1, x0, x1, x2)
    }
}

#[inline]
pub fn hermite4(t: f32, y0: f32, y1: f32, y2: f32, y3: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}

#[inline]
pub fn read_interpolated(buf: &[f32], pos: f64) -> f32 {
    if buf.is_empty() || pos < 0.0 {
        return 0.0;
    }
    let idx = pos.floor() as usize;
    if idx >= buf.len() {
        return 0.0;
    }
    let frac = (pos - idx as f64) as f32;
    let get = |i: isize| -> f32 {
        if i < 0 || (i as usize) >= buf.len() {
            0.0
        } else {
            buf[i as usize]
        }
    };
    let i = idx as isize;
    hermite4(frac, get(i - 1), get(i), get(i + 1), get(i + 2))
}

#[derive(Debug, Clone)]
struct CombFilter {
    buf: Vec<f32>,
    idx: usize,
    filter_store: f32,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            buf: vec![0.0; size.max(16)],
            idx: 0,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32, feedback: f32, damp: f32) -> f32 {
        let output = self.buf[self.idx];
        self.filter_store = output * (1.0 - damp) + self.filter_store * damp;
        if self.filter_store.abs() < 1e-24 {
            self.filter_store = 0.0;
        }
        self.buf[self.idx] = input + self.filter_store * feedback;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
struct AllpassFilter {
    buf: Vec<f32>,
    idx: usize,
}

impl AllpassFilter {
    fn new(size: usize) -> Self {
        Self {
            buf: vec![0.0; size.max(8)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let bufout = self.buf[self.idx];
        let output = -input + bufout;
        self.buf[self.idx] = input + bufout * 0.5;
        self.idx += 1;
        if self.idx >= self.buf.len() {
            self.idx = 0;
        }
        output
    }
}

/// Stereo Schroeder/Freeverb-style algorithmic reverb with parallel damped combs + series allpasses.
#[derive(Debug, Clone)]
pub struct StereoReverb {
    combs_l: Vec<CombFilter>,
    combs_r: Vec<CombFilter>,
    allpasses_l: Vec<AllpassFilter>,
    allpasses_r: Vec<AllpassFilter>,
}

impl StereoReverb {
    pub fn new(sample_rate: f32) -> Self {
        let scale = (sample_rate.max(8000.0) / 44100.0) as f64;
        let comb_tunings = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        let allpass_tunings = [556, 441, 341, 225];
        let spread = 23;

        let combs_l = comb_tunings
            .iter()
            .map(|&t| CombFilter::new(((t as f64) * scale).round() as usize))
            .collect();
        let combs_r = comb_tunings
            .iter()
            .map(|&t| CombFilter::new((((t + spread) as f64) * scale).round() as usize))
            .collect();
        let allpasses_l = allpass_tunings
            .iter()
            .map(|&t| AllpassFilter::new(((t as f64) * scale).round() as usize))
            .collect();
        let allpasses_r = allpass_tunings
            .iter()
            .map(|&t| AllpassFilter::new((((t + spread) as f64) * scale).round() as usize))
            .collect();

        Self {
            combs_l,
            combs_r,
            allpasses_l,
            allpasses_r,
        }
    }

    #[inline]
    pub fn process(&mut self, in_l: f32, in_r: f32, room_size: f32, damp: f32) -> (f32, f32) {
        let feedback = 0.72 + room_size.clamp(0.0, 1.0) * 0.24;
        let d = damp.clamp(0.05, 0.85);
        let mono_in = (in_l + in_r) * 0.015;

        let mut out_l = 0.0;
        let mut out_r = 0.0;
        for c in &mut self.combs_l {
            out_l += c.process(mono_in, feedback, d);
        }
        for c in &mut self.combs_r {
            out_r += c.process(mono_in, feedback, d);
        }
        for ap in &mut self.allpasses_l {
            out_l = ap.process(out_l);
        }
        for ap in &mut self.allpasses_r {
            out_r = ap.process(out_r);
        }

        (out_l * 1.4, out_r * 1.4)
    }
}

/// Phase-locked stereo OLA pitch shifter preserving exact input length.
pub fn ola_pitch_shift(
    in_l: &[f32],
    in_r: &[f32],
    sample_rate: f32,
    semitones: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    if semitones.abs() < 0.01 {
        return (in_l[..n].to_vec(), in_r[..n].to_vec());
    }

    let ratio = 2.0_f64.powf(semitones as f64 / 12.0);
    let stretched_len = ((n as f64) * ratio).round().max(16.0) as usize;

    let win_size = ((0.036 * sample_rate) as usize).clamp(256, 2048) & !1;
    let syn_hop = (win_size / 2).max(64);
    let ana_hop_f = (syn_hop as f64) / ratio;
    let search_rad = (win_size / 4).min(256);

    let mut hann = Vec::with_capacity(win_size);
    for i in 0..win_size {
        let phase = (i as f32) / (win_size as f32);
        hann.push(0.5 * (1.0 - (2.0 * PI * phase).cos()));
    }

    let mut acc_l = vec![0.0_f32; stretched_len + win_size];
    let mut acc_r = vec![0.0_f32; stretched_len + win_size];
    let mut acc_w = vec![0.0_f32; stretched_len + win_size];

    let mut out_pos: usize = 0;
    let mut frame_idx: usize = 0;

    while out_pos < stretched_len {
        let nominal_in = ((frame_idx as f64) * ana_hop_f).round() as isize;
        let mut best_in = nominal_in.clamp(0, n.saturating_sub(1) as isize) as usize;

        if frame_idx > 0 && out_pos + syn_hop < acc_l.len() && n > win_size {
            let mut best_score = f32::NEG_INFINITY;
            let start_cand = nominal_in.saturating_sub(search_rad as isize).max(0) as usize;
            let end_cand = (nominal_in + search_rad as isize)
                .min((n.saturating_sub(win_size)) as isize)
                .max(start_cand as isize) as usize;

            let check_len = (syn_hop / 2).min(192);
            let mut cand = start_cand;
            while cand <= end_cand {
                let mut corr = 0.0_f32;
                let mut energy = 1e-6_f32;
                for k in (0..check_len).step_by(2) {
                    let ref_s = acc_l[out_pos + k] + acc_r[out_pos + k];
                    let cur_s = in_l[cand + k] + in_r[cand + k];
                    corr += ref_s * cur_s;
                    energy += cur_s * cur_s;
                }
                let score = corr / energy.sqrt();
                if score > best_score {
                    best_score = score;
                    best_in = cand;
                }
                cand += 2;
            }
        }

        for k in 0..win_size {
            let src_idx = best_in + k;
            let w = hann[k];
            let sl = if src_idx < n { in_l[src_idx] } else { 0.0 };
            let sr_s = if src_idx < n { in_r[src_idx] } else { 0.0 };
            acc_l[out_pos + k] += sl * w;
            acc_r[out_pos + k] += sr_s * w;
            acc_w[out_pos + k] += w;
        }

        out_pos += syn_hop;
        frame_idx += 1;
    }

    for i in 0..stretched_len {
        let w = acc_w[i];
        if w > 1e-4 {
            acc_l[i] /= w;
            acc_r[i] /= w;
        }
    }

    let mut out_l = vec![0.0_f32; n];
    let mut out_r = vec![0.0_f32; n];
    let step = (stretched_len.saturating_sub(1) as f64) / (n.saturating_sub(1).max(1) as f64);

    for i in 0..n {
        let pos = (i as f64) * step;
        out_l[i] = read_interpolated(&acc_l[..stretched_len], pos);
        out_r[i] = read_interpolated(&acc_r[..stretched_len], pos);
    }

    (out_l, out_r)
}

/// Transparent soft-clipper: linear below 0.85, smoothly saturates toward +-0.99.
#[inline]
pub fn soft_clip(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let ax = x.abs();
    if ax <= 0.85 {
        x
    } else {
        let excess = (ax - 0.85) / 0.14;
        x.signum() * (0.85 + 0.14 * excess.tanh())
    }
}

/// Raised-cosine fade-in / fade-out envelope in [0.0, 1.0].
#[inline]
pub fn crossfade_gain(pos: usize, len: usize, fade_samples: usize) -> f32 {
    if fade_samples == 0 || len == 0 {
        return 1.0;
    }
    let f = fade_samples.min(len / 2).max(1);
    if pos < f {
        let t = pos as f32 / f as f32;
        0.5 * (1.0 - (PI * t).cos())
    } else if pos + f >= len {
        let rem = len.saturating_sub(1).saturating_sub(pos);
        let t = rem as f32 / f as f32;
        0.5 * (1.0 - (PI * t).cos())
    } else {
        1.0
    }
}

/// Fast deterministic xorshift64 PRNG for repeatable lo-fi phone crackle / noise.
#[derive(Debug, Clone)]
pub struct FastRng {
    state: u64,
}

impl FastRng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).max(1),
        }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    #[inline]
    pub fn next_f32_bipolar(&mut self) -> f32 {
        let u = (self.next_u64() >> 40) as f32 / ((1_u32 << 24) as f32);
        u * 2.0 - 1.0
    }
}
