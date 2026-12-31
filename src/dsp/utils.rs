use std::f32::consts::{PI, TAU};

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

pub fn fft_in_place(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    if n <= 1 || n != im.len() || !n.is_power_of_two() {
        return;
    }

    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }

    let sign = if inverse { 1.0_f32 } else { -1.0_f32 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * TAU / (len as f32);
        let wlen_re = ang.cos();
        let wlen_im = ang.sin();
        let mut i = 0usize;
        while i < n {
            let mut w_re = 1.0_f32;
            let mut w_im = 0.0_f32;
            for k in 0..half {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + half] * w_re - im[i + k + half] * w_im;
                let v_im = re[i + k + half] * w_im + im[i + k + half] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + half] = u_re - v_re;
                im[i + k + half] = u_im - v_im;
                let next_re = w_re * wlen_re - w_im * wlen_im;
                let next_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_re;
                w_im = next_im;
            }
            i += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f32);
        for i in 0..n {
            re[i] *= inv_n;
            im[i] *= inv_n;
        }
    }
}

pub fn cepstral_formant_shift(
    in_l: &[f32],
    in_r: &[f32],
    sample_rate: f32,
    semitones: f32,
) -> (Vec<f32>, Vec<f32>) {
    let n = in_l.len().min(in_r.len());
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    if semitones.abs() < 0.02 {
        return (in_l[..n].to_vec(), in_r[..n].to_vec());
    }

    let sr = sample_rate.max(8000.0);
    let fft_size: usize = 1024;
    let half = fft_size / 2;
    let hop = fft_size / 4;
    let alpha = 2.0_f32.powf(semitones.clamp(-12.0, 12.0) / 12.0);
    let lifter_cut = ((sr / 580.0).round() as usize).clamp(14, half / 2);

    let mut hann = vec![0.0_f32; fft_size];
    for i in 0..fft_size {
        hann[i] = 0.5 * (1.0 - (TAU * i as f32 / fft_size as f32).cos());
    }

    let mut out_l = vec![0.0_f32; n];
    let mut out_r = vec![0.0_f32; n];
    let mut acc_w = vec![0.0_f32; n];

    let mut re_l = vec![0.0_f32; fft_size];
    let mut im_l = vec![0.0_f32; fft_size];
    let mut re_r = vec![0.0_f32; fft_size];
    let mut im_r = vec![0.0_f32; fft_size];
    let mut cep_re = vec![0.0_f32; fft_size];
    let mut cep_im = vec![0.0_f32; fft_size];
    let mut gains = vec![1.0_f32; half + 1];

    let mut pos: isize = -(half as isize);
    while pos < n as isize {
        for k in 0..fft_size {
            let idx = pos + k as isize;
            let w = hann[k];
            if idx >= 0 && (idx as usize) < n {
                re_l[k] = in_l[idx as usize] * w;
                re_r[k] = in_r[idx as usize] * w;
            } else {
                re_l[k] = 0.0;
                re_r[k] = 0.0;
            }
            im_l[k] = 0.0;
            im_r[k] = 0.0;
        }

        fft_in_place(&mut re_l, &mut im_l, false);
        fft_in_place(&mut re_r, &mut im_r, false);

        for k in 0..=half {
            let p_l = re_l[k] * re_l[k] + im_l[k] * im_l[k];
            let p_r = re_r[k] * re_r[k] + im_r[k] * im_r[k];
            let mag = (0.5 * (p_l + p_r)).sqrt();
            let lm = (mag + 1e-5).ln();
            cep_re[k] = lm;
            cep_im[k] = 0.0;
            if k > 0 && k < half {
                cep_re[fft_size - k] = lm;
                cep_im[fft_size - k] = 0.0;
            }
        }

        fft_in_place(&mut cep_re, &mut cep_im, true);

        for q in 0..fft_size {
            let dist = q.min(fft_size - q);
            let w = if dist < lifter_cut {
                let t = dist as f32 / lifter_cut as f32;
                0.5 * (1.0 + (PI * t).cos())
            } else {
                0.0
            };
            cep_re[q] *= w;
            cep_im[q] = 0.0;
        }

        fft_in_place(&mut cep_re, &mut cep_im, false);

        gains[0] = 1.0;
        for k in 1..=half {
            let src_f = ((k as f32) / alpha).clamp(1.0, half as f32);
            let idx0 = (src_f.floor() as usize).min(half);
            let idx1 = (idx0 + 1).min(half);
            let frac = src_f - idx0 as f32;
            let warped = cep_re[idx0] * (1.0 - frac) + cep_re[idx1] * frac;
            let orig = cep_re[k];
            let diff = (warped - orig).clamp(-1.85, 1.85);
            gains[k] = diff.exp();
        }

        for k in 0..=half {
            let g = gains[k];
            re_l[k] *= g;
            im_l[k] *= g;
            re_r[k] *= g;
            im_r[k] *= g;
            if k > 0 && k < half {
                let m = fft_size - k;
                re_l[m] *= g;
                im_l[m] *= g;
                re_r[m] *= g;
                im_r[m] *= g;
            }
        }

        fft_in_place(&mut re_l, &mut im_l, true);
        fft_in_place(&mut re_r, &mut im_r, true);

        for k in 0..fft_size {
            let idx = pos + k as isize;
            if idx >= 0 && (idx as usize) < n {
                let u = idx as usize;
                let w = hann[k];
                out_l[u] += re_l[k] * w;
                out_r[u] += re_r[k] * w;
                acc_w[u] += w * w;
            }
        }

        pos += hop as isize;
    }

    for i in 0..n {
        let w = acc_w[i];
        if w > 1e-4 {
            out_l[i] /= w;
            out_r[i] /= w;
        } else {
            out_l[i] = in_l[i];
            out_r[i] = in_r[i];
        }
    }

    (out_l, out_r)
}

pub fn detect_pitch_hz(mono: &[f32], sample_rate: f32) -> Option<f32> {
    let n = mono.len();
    let sr = sample_rate.max(8000.0);
    let min_lag = ((sr / 880.0).floor() as usize).max(8);
    let max_lag = ((sr / 75.0).ceil() as usize).min(n / 2);
    if max_lag <= min_lag + 4 || n < max_lag * 2 {
        return None;
    }

    let mut energy = 0.0_f32;
    for &s in mono {
        energy += s * s;
    }
    let rms = (energy / n as f32).sqrt();
    if rms < 0.006 {
        return None;
    }

    let half_w = n - max_lag;
    let mut diff = vec![0.0_f32; max_lag + 1];
    for tau in 1..=max_lag {
        let mut sum = 0.0_f32;
        for j in 0..half_w {
            let d = mono[j] - mono[j + tau];
            sum += d * d;
        }
        diff[tau] = sum;
    }

    let mut cmnd = vec![1.0_f32; max_lag + 1];
    let mut running = 0.0_f32;
    for tau in 1..=max_lag {
        running += diff[tau];
        cmnd[tau] = if running > 1e-9 {
            diff[tau] * (tau as f32) / running
        } else {
            1.0
        };
    }

    let mut best_tau = None;
    let mut tau = min_lag;
    while tau < max_lag {
        if cmnd[tau] < 0.18 {
            while tau + 1 < max_lag && cmnd[tau + 1] < cmnd[tau] {
                tau += 1;
            }
            best_tau = Some(tau);
            break;
        }
        tau += 1;
    }

    let tau_idx = match best_tau {
        Some(t) => t,
        None => {
            let mut min_v = f32::INFINITY;
            let mut min_i = 0usize;
            for t in min_lag..max_lag {
                if cmnd[t] < min_v {
                    min_v = cmnd[t];
                    min_i = t;
                }
            }
            if min_v < 0.32 && min_i > 0 {
                min_i
            } else {
                return None;
            }
        }
    };

    let better_tau = if tau_idx > 1 && tau_idx + 1 <= max_lag {
        let s0 = cmnd[tau_idx - 1];
        let s1 = cmnd[tau_idx];
        let s2 = cmnd[tau_idx + 1];
        let denom = 2.0 * (2.0 * s1 - s2 - s0);
        if denom.abs() > 1e-6 {
            tau_idx as f32 + (s2 - s0) / denom
        } else {
            tau_idx as f32
        }
    } else {
        tau_idx as f32
    };

    if better_tau > 1.0 {
        Some(sr / better_tau)
    } else {
        None
    }
}

pub fn diatonic_voice_intervals(
    detected_hz: f32,
    key_root: i32,
    scale_degrees: &[i32; 7],
) -> [f32; 4] {
    let midi = 69.0 + 12.0 * (detected_hz.max(40.0) / 440.0).log2();
    let midi_i = midi.round() as i32;
    let rel_pc = (midi_i - key_root).rem_euclid(12);

    let mut best_deg = 0usize;
    let mut best_dist = 99i32;
    for (idx, &deg_pc) in scale_degrees.iter().enumerate() {
        let d = (rel_pc - deg_pc).abs();
        let circ = d.min(12 - d);
        if circ < best_dist {
            best_dist = circ;
            best_deg = idx;
        }
    }

    let step_semitones = |deg_offset: isize| -> f32 {
        let raw = best_deg as isize + deg_offset;
        let oct_shift = raw.div_euclid(7) as i32;
        let target_deg = raw.rem_euclid(7) as usize;
        let target_rel = scale_degrees[target_deg] + oct_shift * 12;
        (target_rel - scale_degrees[best_deg]) as f32
    };

    [step_semitones(2), step_semitones(4), 12.0, -12.0]
}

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

    #[inline]
    pub fn next_f32_unipolar(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / ((1_u32 << 24) as f32)
    }
}
