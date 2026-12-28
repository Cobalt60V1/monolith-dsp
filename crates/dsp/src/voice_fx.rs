use std::f32::consts::{PI, TAU};

use crate::processor::coeff_from_ms;

const PITCH_BUF_LEN: usize = 8192;
const PITCH_BUF_MASK: usize = PITCH_BUF_LEN - 1;
const MAX_VOCODER_BANDS: usize = 32;

#[derive(Debug, Clone, Copy)]
struct FxBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl FxBiquad {
    fn identity() -> Self {
        Self {
            b0: 1.0_f32,
            b1: 0.0_f32,
            b2: 0.0_f32,
            a1: 0.0_f32,
            a2: 0.0_f32,
            z1: 0.0_f32,
            z2: 0.0_f32,
        }
    }

    fn set_identity(&mut self) {
        self.b0 = 1.0_f32;
        self.b1 = 0.0_f32;
        self.b2 = 0.0_f32;
        self.a1 = 0.0_f32;
        self.a2 = 0.0_f32;
    }

    fn reset(&mut self) {
        self.z1 = 0.0_f32;
        self.z2 = 0.0_f32;
    }

    fn set_highpass(&mut self, sr: f32, freq_hz: f32, q: f32) {
        let f = freq_hz.clamp(20.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0_f32 * q.max(0.1_f32));
        let a0 = 1.0_f32 + alpha;

        self.b0 = ((1.0_f32 + cos_w0) * 0.5_f32) / a0;
        self.b1 = (-(1.0_f32 + cos_w0)) / a0;
        self.b2 = ((1.0_f32 + cos_w0) * 0.5_f32) / a0;
        self.a1 = (-2.0_f32 * cos_w0) / a0;
        self.a2 = (1.0_f32 - alpha) / a0;
    }

    fn set_lowpass(&mut self, sr: f32, freq_hz: f32, q: f32) {
        let f = freq_hz.clamp(40.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0_f32 * q.max(0.1_f32));
        let a0 = 1.0_f32 + alpha;

        self.b0 = ((1.0_f32 - cos_w0) * 0.5_f32) / a0;
        self.b1 = (1.0_f32 - cos_w0) / a0;
        self.b2 = ((1.0_f32 - cos_w0) * 0.5_f32) / a0;
        self.a1 = (-2.0_f32 * cos_w0) / a0;
        self.a2 = (1.0_f32 - alpha) / a0;
    }

    fn set_peaking(&mut self, sr: f32, freq_hz: f32, gain_db: f32, q: f32) {
        if gain_db.abs() < 0.05_f32 {
            self.set_identity();
            return;
        }
        let a = 10.0_f32.powf(gain_db.clamp(-18.0_f32, 18.0_f32) / 40.0_f32);
        let f = freq_hz.clamp(40.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0_f32 * q.max(0.1_f32));
        let a0 = 1.0_f32 + alpha / a;

        self.b0 = (1.0_f32 + alpha * a) / a0;
        self.b1 = (-2.0_f32 * cos_w0) / a0;
        self.b2 = (1.0_f32 - alpha * a) / a0;
        self.a1 = (-2.0_f32 * cos_w0) / a0;
        self.a2 = (1.0_f32 - alpha / a) / a0;
    }

    fn set_lowshelf(&mut self, sr: f32, freq_hz: f32, gain_db: f32, slope: f32) {
        if gain_db.abs() < 0.05_f32 {
            self.set_identity();
            return;
        }
        let a = 10.0_f32.powf(gain_db.clamp(-18.0_f32, 18.0_f32) / 40.0_f32);
        let f = freq_hz.clamp(30.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.2_f32, 1.5_f32);
        let alpha = sin_w0
            * 0.5_f32
            * ((a + 1.0_f32 / a) * (1.0_f32 / s - 1.0_f32) + 2.0_f32)
                .max(0.0_f32)
                .sqrt();
        let two_sqrt_a_alpha = 2.0_f32 * a.sqrt() * alpha;
        let a0 = (a + 1.0_f32) + (a - 1.0_f32) * cos_w0 + two_sqrt_a_alpha;

        self.b0 = (a * ((a + 1.0_f32) - (a - 1.0_f32) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (2.0_f32 * a * ((a - 1.0_f32) - (a + 1.0_f32) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0_f32) - (a - 1.0_f32) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (-2.0_f32 * ((a - 1.0_f32) + (a + 1.0_f32) * cos_w0)) / a0;
        self.a2 = ((a + 1.0_f32) + (a - 1.0_f32) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    fn set_highshelf(&mut self, sr: f32, freq_hz: f32, gain_db: f32, slope: f32) {
        if gain_db.abs() < 0.05_f32 {
            self.set_identity();
            return;
        }
        let a = 10.0_f32.powf(gain_db.clamp(-18.0_f32, 18.0_f32) / 40.0_f32);
        let f = freq_hz.clamp(200.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let s = slope.clamp(0.2_f32, 1.5_f32);
        let alpha = sin_w0
            * 0.5_f32
            * ((a + 1.0_f32 / a) * (1.0_f32 / s - 1.0_f32) + 2.0_f32)
                .max(0.0_f32)
                .sqrt();
        let two_sqrt_a_alpha = 2.0_f32 * a.sqrt() * alpha;
        let a0 = (a + 1.0_f32) - (a - 1.0_f32) * cos_w0 + two_sqrt_a_alpha;

        self.b0 = (a * ((a + 1.0_f32) + (a - 1.0_f32) * cos_w0 + two_sqrt_a_alpha)) / a0;
        self.b1 = (-2.0_f32 * a * ((a - 1.0_f32) + (a + 1.0_f32) * cos_w0)) / a0;
        self.b2 = (a * ((a + 1.0_f32) + (a - 1.0_f32) * cos_w0 - two_sqrt_a_alpha)) / a0;
        self.a1 = (2.0_f32 * ((a - 1.0_f32) - (a + 1.0_f32) * cos_w0)) / a0;
        self.a2 = ((a + 1.0_f32) - (a - 1.0_f32) * cos_w0 - two_sqrt_a_alpha) / a0;
    }

    fn set_bandpass_0db(&mut self, sr: f32, freq_hz: f32, q: f32) {
        let f = freq_hz.clamp(60.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0_f32 * q.max(0.2_f32));
        let a0 = 1.0_f32 + alpha;

        self.b0 = alpha / a0;
        self.b1 = 0.0_f32;
        self.b2 = -alpha / a0;
        self.a1 = (-2.0_f32 * cos_w0) / a0;
        self.a2 = (1.0_f32 - alpha) / a0;
    }

    fn set_allpass(&mut self, sr: f32, freq_hz: f32, q: f32) {
        let f = freq_hz.clamp(80.0_f32, sr * 0.45_f32);
        let w0 = 2.0_f32 * PI * f / sr;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0_f32 * q.max(0.2_f32));
        let a0 = 1.0_f32 + alpha;

        self.b0 = (1.0_f32 - alpha) / a0;
        self.b1 = (-2.0_f32 * cos_w0) / a0;
        self.b2 = 1.0_f32;
        self.a1 = (-2.0_f32 * cos_w0) / a0;
        self.a2 = (1.0_f32 - alpha) / a0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        if self.z1.abs() < 1e-24_f32 {
            self.z1 = 0.0_f32;
        }
        if self.z2.abs() < 1e-24_f32 {
            self.z2 = 0.0_f32;
        }
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub struct VoiceFxSettings {
    pub enabled: bool,
    pub pitch_semitones: f32,
    pub formant_shift: f32,
    pub dry_wet_pct: f32,
    pub ring_mod_enabled: bool,
    pub ring_mod_mix: f32,
    pub ring_mod_hz: f32,
    pub vocoder_enabled: bool,
    pub vocoder_mix: f32,
    pub vocoder_bands: f32,
    pub radio_enabled: bool,
    pub radio_drive: f32,
    pub radio_static: f32,
    pub anonymizer_enabled: bool,
    pub anonymizer_depth: f32,
    pub anonymizer_jitter: f32,
    pub bitcrush_enabled: bool,
    pub bitcrush_bits: f32,
    pub bitcrush_downsample: f32,
}

impl Default for VoiceFxSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            pitch_semitones: 0.0_f32,
            formant_shift: 0.0_f32,
            dry_wet_pct: 100.0_f32,
            ring_mod_enabled: false,
            ring_mod_mix: 45.0_f32,
            ring_mod_hz: 165.0_f32,
            vocoder_enabled: false,
            vocoder_mix: 60.0_f32,
            vocoder_bands: 16.0_f32,
            radio_enabled: false,
            radio_drive: 55.0_f32,
            radio_static: 18.0_f32,
            anonymizer_enabled: false,
            anonymizer_depth: 65.0_f32,
            anonymizer_jitter: 30.0_f32,
            bitcrush_enabled: false,
            bitcrush_bits: 6.0_f32,
            bitcrush_downsample: 4.0_f32,
        }
    }
}

impl VoiceFxSettings {
    pub fn any_active(&self) -> bool {
        if !self.enabled || self.dry_wet_pct <= 0.1_f32 {
            return false;
        }
        self.pitch_semitones.abs() > 0.05_f32
            || self.formant_shift.abs() > 0.05_f32
            || self.ring_mod_enabled
            || self.vocoder_enabled
            || self.radio_enabled
            || self.anonymizer_enabled
            || self.bitcrush_enabled
    }
}

pub struct VoiceFxProcessor {
    sr: f32,
    // Двухголовочный delay-line Pitch Shifter
    pitch_buf: Vec<f32>,
    pitch_write: usize,
    pitch_phasor: f32,
    // Формантный банк (5 фильтров)
    formant_low: FxBiquad,
    formant_high: FxBiquad,
    formant_f1: FxBiquad,
    formant_f2: FxBiquad,
    formant_cut: FxBiquad,
    cached_formant: f32,
    // Анонимайзер (2 LFO + 3 allpass)
    anon_lfo1: f32,
    anon_lfo2: f32,
    anon_ap: [FxBiquad; 3],
    // Ring Mod
    ring_phase: f32,
    // Многополосный Вокодер (до 32 полос)
    voc_mod_bpf: [FxBiquad; MAX_VOCODER_BANDS],
    voc_car_bpf: [FxBiquad; MAX_VOCODER_BANDS],
    voc_env: [f32; MAX_VOCODER_BANDS],
    voc_sibilance_hp: FxBiquad,
    voc_car_phase: [f32; 3],
    cached_voc_bands: usize,
    // Рация / Walkie-Talkie
    radio_hp1: FxBiquad,
    radio_hp2: FxBiquad,
    radio_lp1: FxBiquad,
    radio_lp2: FxBiquad,
    radio_mid: FxBiquad,
    radio_noise_bp: FxBiquad,
    rng_state: u32,
    // Bitcrush / Downsample
    bc_counter: u32,
    bc_held: f32,
}

impl VoiceFxProcessor {
    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate.max(8_000)) as f32;
        let mut p = Self {
            sr,
            pitch_buf: vec![0.0_f32; PITCH_BUF_LEN],
            pitch_write: 0,
            pitch_phasor: 0.0_f32,
            formant_low: FxBiquad::identity(),
            formant_high: FxBiquad::identity(),
            formant_f1: FxBiquad::identity(),
            formant_f2: FxBiquad::identity(),
            formant_cut: FxBiquad::identity(),
            cached_formant: 999.0_f32,
            anon_lfo1: 0.0_f32,
            anon_lfo2: 1.3_f32,
            anon_ap: [FxBiquad::identity(); 3],
            ring_phase: 0.0_f32,
            voc_mod_bpf: [FxBiquad::identity(); MAX_VOCODER_BANDS],
            voc_car_bpf: [FxBiquad::identity(); MAX_VOCODER_BANDS],
            voc_env: [0.0_f32; MAX_VOCODER_BANDS],
            voc_sibilance_hp: FxBiquad::identity(),
            voc_car_phase: [0.0_f32; 3],
            cached_voc_bands: 0,
            radio_hp1: FxBiquad::identity(),
            radio_hp2: FxBiquad::identity(),
            radio_lp1: FxBiquad::identity(),
            radio_lp2: FxBiquad::identity(),
            radio_mid: FxBiquad::identity(),
            radio_noise_bp: FxBiquad::identity(),
            rng_state: 0x27C0_BA17,
            bc_counter: 0,
            bc_held: 0.0_f32,
        };
        p.init_fixed_filters();
        p.configure_vocoder_bands(16);
        p
    }

    fn init_fixed_filters(&mut self) {
        self.anon_ap[0].set_allpass(self.sr, 420.0_f32, 1.4_f32);
        self.anon_ap[1].set_allpass(self.sr, 1180.0_f32, 1.6_f32);
        self.anon_ap[2].set_allpass(self.sr, 2650.0_f32, 1.8_f32);

        self.voc_sibilance_hp
            .set_highpass(self.sr, 4200.0_f32, 0.7071_f32);

        self.radio_hp1.set_highpass(self.sr, 360.0_f32, 0.7071_f32);
        self.radio_hp2.set_highpass(self.sr, 360.0_f32, 0.7071_f32);
        self.radio_lp1.set_lowpass(self.sr, 3050.0_f32, 0.7071_f32);
        self.radio_lp2.set_lowpass(self.sr, 3050.0_f32, 0.7071_f32);
        self.radio_mid
            .set_peaking(self.sr, 1450.0_f32, 7.5_f32, 1.9_f32);
        self.radio_noise_bp
            .set_bandpass_0db(self.sr, 2100.0_f32, 0.9_f32);
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let next = (sample_rate.max(8_000)) as f32;
        if (next - self.sr).abs() > 1.0_f32 {
            self.sr = next;
            self.reset();
            self.init_fixed_filters();
            self.cached_formant = 999.0_f32;
            let bands = self.cached_voc_bands.max(8);
            self.cached_voc_bands = 0;
            self.configure_vocoder_bands(bands);
        }
    }

    pub fn reset(&mut self) {
        self.pitch_buf.fill(0.0_f32);
        self.pitch_write = 0;
        self.pitch_phasor = 0.0_f32;
        self.formant_low.reset();
        self.formant_high.reset();
        self.formant_f1.reset();
        self.formant_f2.reset();
        self.formant_cut.reset();
        for ap in &mut self.anon_ap {
            ap.reset();
        }
        for i in 0..MAX_VOCODER_BANDS {
            self.voc_mod_bpf[i].reset();
            self.voc_car_bpf[i].reset();
            self.voc_env[i] = 0.0_f32;
        }
        self.voc_sibilance_hp.reset();
        self.radio_hp1.reset();
        self.radio_hp2.reset();
        self.radio_lp1.reset();
        self.radio_lp2.reset();
        self.radio_mid.reset();
        self.radio_noise_bp.reset();
        self.bc_counter = 0;
        self.bc_held = 0.0_f32;
    }

    fn configure_vocoder_bands(&mut self, bands: usize) {
        let n = bands.clamp(8, MAX_VOCODER_BANDS);
        if n == self.cached_voc_bands {
            return;
        }
        self.cached_voc_bands = n;
        let min_f = 140.0_f32;
        let max_f = (self.sr * 0.32_f32).min(5600.0_f32);
        let ratio = max_f / min_f;
        let q = ((n as f32) * 0.36_f32).clamp(3.0_f32, 9.0_f32);

        for i in 0..n {
            let t = (i as f32) / ((n - 1) as f32);
            let fc = min_f * ratio.powf(t);
            self.voc_mod_bpf[i].set_bandpass_0db(self.sr, fc, q);
            self.voc_mod_bpf[i].reset();
            self.voc_car_bpf[i].set_bandpass_0db(self.sr, fc, q);
            self.voc_car_bpf[i].reset();
            self.voc_env[i] = 0.0_f32;
        }
    }

    fn sync_formant_filters(&mut self, eff_formant: f32) {
        if (eff_formant - self.cached_formant).abs() < 0.05_f32 {
            return;
        }
        self.cached_formant = eff_formant;
        let norm = (eff_formant / 12.0_f32).clamp(-1.0_f32, 1.0_f32);
        let mag = norm.abs();

        if mag < 0.01_f32 {
            self.formant_low.set_identity();
            self.formant_high.set_identity();
            self.formant_f1.set_identity();
            self.formant_f2.set_identity();
            self.formant_cut.set_identity();
            return;
        }

        // Тилт грудных/головных частот + смещение двух основных формант речи (F1, F2)
        self.formant_low
            .set_lowshelf(self.sr, 340.0_f32, -norm * 10.5_f32, 0.85_f32);
        self.formant_high
            .set_highshelf(self.sr, 2350.0_f32, norm * 10.5_f32, 0.85_f32);

        let f1 = 560.0_f32 * 2.0_f32.powf(norm * 0.72_f32);
        let f2 = 1650.0_f32 * 2.0_f32.powf(norm * 0.72_f32);
        let f_cut = 1550.0_f32 * 2.0_f32.powf(-norm * 0.42_f32);

        self.formant_f1
            .set_peaking(self.sr, f1, mag * 7.5_f32, 2.2_f32);
        self.formant_f2
            .set_peaking(self.sr, f2, mag * 7.0_f32, 2.4_f32);
        self.formant_cut
            .set_peaking(self.sr, f_cut, -mag * 6.0_f32, 1.8_f32);
    }

    pub fn sync_params(&mut self, s: &VoiceFxSettings) {
        let anon_formant = if s.anonymizer_enabled {
            -(s.anonymizer_depth / 100.0_f32) * 5.2_f32
        } else {
            0.0_f32
        };
        let eff_formant = (s.formant_shift + anon_formant).clamp(-12.0_f32, 12.0_f32);
        self.sync_formant_filters(eff_formant);

        if s.vocoder_enabled {
            self.configure_vocoder_bands(s.vocoder_bands.round() as usize);
        }
    }

    #[inline]
    fn next_white_noise(&mut self) -> f32 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng_state = x;
        ((x as f32) / (u32::MAX as f32)) * 2.0_f32 - 1.0_f32
    }

    #[inline]
    fn read_pitch_delay(&self, delay_samples: f32) -> f32 {
        let max_d = (PITCH_BUF_LEN - 4) as f32;
        let d = delay_samples.clamp(1.0_f32, max_d);
        let d_int = d.floor() as usize;
        let frac = d - (d_int as f32);
        let i0 = (self.pitch_write + PITCH_BUF_LEN - d_int) & PITCH_BUF_MASK;
        let i1 = (i0 + PITCH_BUF_LEN - 1) & PITCH_BUF_MASK;
        let s0 = self.pitch_buf[i0];
        let s1 = self.pitch_buf[i1];
        s0 + (s1 - s0) * frac
    }

    #[inline]
    fn process_pitch(&mut self, x: f32, semitones: f32) -> f32 {
        self.pitch_write = (self.pitch_write + 1) & PITCH_BUF_MASK;
        self.pitch_buf[self.pitch_write] = x;

        if semitones.abs() < 0.04_f32 {
            return x;
        }

        let win = (0.026_f32 * self.sr).clamp(512.0_f32, 4096.0_f32);
        let ratio = 2.0_f32.powf(semitones.clamp(-14.0_f32, 14.0_f32) / 12.0_f32);
        let inc = (1.0_f32 - ratio) / win;
        self.pitch_phasor = (self.pitch_phasor + inc).rem_euclid(1.0_f32);

        let p1 = self.pitch_phasor;
        let p2 = (p1 + 0.5_f32).rem_euclid(1.0_f32);

        let w1 = 0.5_f32 * (1.0_f32 - (TAU * p1).cos());
        let w2 = 0.5_f32 * (1.0_f32 - (TAU * p2).cos());

        let y1 = self.read_pitch_delay(2.0_f32 + p1 * win);
        let y2 = self.read_pitch_delay(2.0_f32 + p2 * win);

        y1 * w1 + y2 * w2
    }

    #[inline]
    fn process_vocoder(&mut self, x: f32, pitch_st: f32, mix: f32) -> f32 {
        let n = self.cached_voc_bands.clamp(8, MAX_VOCODER_BANDS);
        let base_hz = (110.0_f32 * 2.0_f32.powf(pitch_st / 12.0_f32)).clamp(55.0_f32, 330.0_f32);
        let freqs = [base_hz, base_hz * 1.498_f32, base_hz * 2.006_f32];

        // Богатый гармониками пилообразный аккорд-несущая
        let mut carrier = 0.0_f32;
        for (i, &f) in freqs.iter().enumerate() {
            self.voc_car_phase[i] = (self.voc_car_phase[i] + f / self.sr).fract();
            carrier += (self.voc_car_phase[i] * 2.0_f32 - 1.0_f32) * 0.38_f32;
        }

        let att_c = coeff_from_ms(3.0_f32, self.sr);
        let rel_c = coeff_from_ms(26.0_f32, self.sr);

        let mut voc_sum = 0.0_f32;
        for i in 0..n {
            let m = self.voc_mod_bpf[i].process(x).abs();
            let c = if m > self.voc_env[i] { att_c } else { rel_c };
            self.voc_env[i] = m + c * (self.voc_env[i] - m);
            let car_band = self.voc_car_bpf[i].process(carrier);
            voc_sum += car_band * self.voc_env[i];
        }

        // Подмешиваем чуточку шипящих согласных для разборчивости речи
        let sib = self.voc_sibilance_hp.process(x) * 0.16_f32;
        let norm_gain = 6.2_f32 / (n as f32).sqrt();
        let wet = ((voc_sum * norm_gain + sib) * 1.15_f32).tanh() * 0.94_f32;

        x * (1.0_f32 - mix) + wet * mix
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32, gate_open: bool, s: &VoiceFxSettings) -> f32 {
        if !s.any_active() {
            // Поддерживаем актуальность буфера питч-шифтера без артефактов при включении
            self.pitch_write = (self.pitch_write + 1) & PITCH_BUF_MASK;
            self.pitch_buf[self.pitch_write] = input;
            return input;
        }

        let dry = input;

        // 1. Анонимайзер LFO (микро-плавание тона) + Pitch Shift
        let anon_pitch_mod = if s.anonymizer_enabled {
            self.anon_lfo1 = (self.anon_lfo1 + TAU * 1.73_f32 / self.sr).rem_euclid(TAU);
            self.anon_lfo2 = (self.anon_lfo2 + TAU * 2.89_f32 / self.sr).rem_euclid(TAU);
            let jitter = (s.anonymizer_jitter / 100.0_f32)
                * (0.85_f32 * self.anon_lfo1.sin() + 0.60_f32 * self.anon_lfo2.sin());
            let depth_bias = -(s.anonymizer_depth / 100.0_f32) * 1.8_f32;
            depth_bias + jitter
        } else {
            0.0_f32
        };

        let eff_pitch = (s.pitch_semitones + anon_pitch_mod).clamp(-14.0_f32, 14.0_f32);
        let mut y = self.process_pitch(input, eff_pitch);

        // 2. Формантный сдвиг (и формантная маска Анонимайзера)
        if self.cached_formant.abs() >= 0.1_f32 {
            y = self.formant_low.process(y);
            y = self.formant_high.process(y);
            y = self.formant_f1.process(y);
            y = self.formant_f2.process(y);
            y = self.formant_cut.process(y);
            y *= 0.88_f32;
        }

        // Фазовая декорреляция Анонимайзера
        if s.anonymizer_enabled {
            let mut ap_y = y;
            for ap in &mut self.anon_ap {
                ap_y = ap.process(ap_y);
            }
            let ap_mix = (s.anonymizer_depth / 100.0_f32) * 0.55_f32;
            y = y * (1.0_f32 - ap_mix) + ap_y * ap_mix;
        }

        // 3. Вокодер
        if s.vocoder_enabled && s.vocoder_mix > 0.5_f32 {
            let mix = (s.vocoder_mix / 100.0_f32).clamp(0.0_f32, 1.0_f32);
            y = self.process_vocoder(y, s.pitch_semitones, mix);
        }

        // 4. Робот / Кольцевая модуляция (Ring Mod)
        if s.ring_mod_enabled && s.ring_mod_mix > 0.5_f32 {
            let hz = s.ring_mod_hz.clamp(30.0_f32, 1200.0_f32);
            self.ring_phase = (self.ring_phase + TAU * hz / self.sr).rem_euclid(TAU);
            let rm = y * self.ring_phase.sin() * 1.38_f32;
            let mix = (s.ring_mod_mix / 100.0_f32).clamp(0.0_f32, 1.0_f32);
            y = y * (1.0_f32 - mix) + rm * mix;
        }

        // 5. Рация / Walkie-Talkie
        if s.radio_enabled {
            let mut r = self.radio_hp1.process(y);
            r = self.radio_hp2.process(r);
            r = self.radio_lp1.process(r);
            r = self.radio_lp2.process(r);
            r = self.radio_mid.process(r);

            let drv = 1.0_f32 + (s.radio_drive / 100.0_f32) * 8.5_f32;
            r = (r * drv).tanh() * 0.88_f32;

            if gate_open && s.radio_static > 0.5_f32 {
                let raw_n = self.next_white_noise();
                let bp_n = self.radio_noise_bp.process(raw_n);
                r += bp_n * (s.radio_static / 100.0_f32) * 0.14_f32;
            }
            y = r;
        }

        // 6. Bitcrush / Glitch
        if s.bitcrush_enabled {
            let step = s.bitcrush_downsample.round().clamp(1.0_f32, 16.0_f32) as u32;
            self.bc_counter += 1;
            if self.bc_counter >= step {
                self.bc_counter = 0;
                self.bc_held = y;
            }
            let bits = s.bitcrush_bits.clamp(2.0_f32, 16.0_f32);
            let levels = 2.0_f32.powf(bits - 1.0_f32);
            y = (self.bc_held * levels).round() / levels;
        }

        // 7. Общий баланс FX DRY / WET + защитный софт-лимитер
        let wet_mix = (s.dry_wet_pct / 100.0_f32).clamp(0.0_f32, 1.0_f32);
        let out = dry * (1.0_f32 - wet_mix) + y * wet_mix;
        out.clamp(-0.98_f32, 0.98_f32)
    }
}