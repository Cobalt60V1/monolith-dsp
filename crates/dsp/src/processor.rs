use std::f32::consts::PI;

use crate::{DriveMode, DEFAULT_EQ_BANDS};

#[derive(Debug, Clone, Copy)]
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
        Self::identity()
    }
}

impl Biquad {
    pub fn identity() -> Self {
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

    pub fn set_identity(&mut self) {
        self.b0 = 1.0_f32;
        self.b1 = 0.0_f32;
        self.b2 = 0.0_f32;
        self.a1 = 0.0_f32;
        self.a2 = 0.0_f32;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0_f32;
        self.z2 = 0.0_f32;
    }

    pub fn set_highpass(&mut self, sr: f32, freq_hz: f32, q: f32) {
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

    pub fn set_peaking(&mut self, sr: f32, freq_hz: f32, gain_db: f32, q: f32) {
        if gain_db.abs() < 0.05_f32 {
            self.set_identity();
            return;
        }
        let a = 10.0_f32.powf(gain_db.clamp(-18.0_f32, 18.0_f32) / 40.0_f32);
        let f = freq_hz.clamp(20.0_f32, sr * 0.45_f32);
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

    pub fn set_lowshelf(&mut self, sr: f32, freq_hz: f32, gain_db: f32, slope: f32) {
        if gain_db.abs() < 0.05_f32 {
            self.set_identity();
            return;
        }
        let a = 10.0_f32.powf(gain_db.clamp(-18.0_f32, 24.0_f32) / 40.0_f32);
        let f = freq_hz.clamp(20.0_f32, sr * 0.45_f32);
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

    pub fn set_bandpass_0db(&mut self, sr: f32, freq_hz: f32, q: f32) {
        let f = freq_hz.clamp(100.0_f32, sr * 0.45_f32);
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

    #[inline]
    pub fn process(&mut self, x: f32) -> f32 {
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

#[inline]
pub fn coeff_from_ms(ms: f32, sr: f32) -> f32 {
    (-1.0_f32 / ((ms.max(0.5_f32) * 0.001_f32) * sr.max(8_000.0_f32))).exp()
}

#[derive(Debug, Clone, Copy)]
pub struct MicDspSettings {
    pub bypass: bool,
    pub muted: bool,
    pub ch_eq_enabled: bool,
    pub ch_gate_enabled: bool,
    pub ch_comp_enabled: bool,
    pub eq_gains_db: [f32; 10],
    pub gate_enabled: bool,
    pub gate_threshold_db: f32,
    pub gate_attack_ms: f32,
    pub gate_hold_ms: f32,
    pub gate_release_ms: f32,
    pub deesser_amount: f32,
    pub highpass_hz: f32,
    pub master_gain_db: f32,
    pub bass_boost_db: f32,
    pub drive_mode: DriveMode,
    pub drive_amount: f32,
}

impl Default for MicDspSettings {
    fn default() -> Self {
        Self {
            bypass: false,
            muted: false,
            ch_eq_enabled: true,
            ch_gate_enabled: true,
            ch_comp_enabled: true,
            eq_gains_db: [0.0_f32; 10],
            gate_enabled: true,
            gate_threshold_db: -36.0_f32,
            gate_attack_ms: 8.0_f32,
            gate_hold_ms: 90.0_f32,
            gate_release_ms: 160.0_f32,
            deesser_amount: 25.0_f32,
            highpass_hz: 75.0_f32,
            master_gain_db: 0.0_f32,
            bass_boost_db: 3.0_f32,
            drive_mode: DriveMode::Clean,
            drive_amount: 1.8_f32,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MicDspSample {
    pub output: f32,
    pub fft_tap: f32,
    pub det_db: f32,
    pub gate_open: bool,
    pub clipping: bool,
}

pub struct MicDspProcessor {
    sr: f32,
    hpf: Biquad,
    eq_bands: [Biquad; 10],
    bass_shelf: Biquad,
    deesser_bpf: Biquad,
    cached_hp_hz: f32,
    cached_eq_db: [f32; 10],
    cached_bass_db: f32,
    // RMS-детектор гейта (единый со шкалой Noise Gate Bar)
    gate_rms_sq: f32,
    gate_is_open: bool,
    gate_hold_left: usize,
    gate_gain: f32,
    // De-Esser
    deess_sib_env: f32,
    deess_full_env: f32,
    deess_gain: f32,
    // Вокальный компрессор
    comp_env: f32,
    comp_gain: f32,
}

impl MicDspProcessor {
    const GATE_HYSTERESIS_DB: f32 = 3.0_f32;

    pub fn new(sample_rate: u32) -> Self {
        let sr = (sample_rate.max(8_000)) as f32;
        let mut proc = Self {
            sr,
            hpf: Biquad::identity(),
            eq_bands: [Biquad::identity(); 10],
            bass_shelf: Biquad::identity(),
            deesser_bpf: Biquad::identity(),
            cached_hp_hz: -1.0_f32,
            cached_eq_db: [999.0_f32; 10],
            cached_bass_db: -999.0_f32,
            gate_rms_sq: 0.0_f32,
            gate_is_open: false,
            gate_hold_left: 0,
            gate_gain: 0.0_f32,
            deess_sib_env: 0.0_f32,
            deess_full_env: 0.0_f32,
            deess_gain: 1.0_f32,
            comp_env: 0.0_f32,
            comp_gain: 1.0_f32,
        };
        proc.deesser_bpf.set_bandpass_0db(sr, 6500.0_f32, 1.1_f32);
        proc
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let new_sr = (sample_rate.max(8_000)) as f32;
        if (new_sr - self.sr).abs() > 1.0_f32 {
            self.sr = new_sr;
            self.reset();
            self.cached_hp_hz = -1.0_f32;
            self.cached_eq_db = [999.0_f32; 10];
            self.cached_bass_db = -999.0_f32;
            self.deesser_bpf.set_bandpass_0db(self.sr, 6500.0_f32, 1.1_f32);
        }
    }

    pub fn reset(&mut self) {
        self.hpf.reset();
        for b in &mut self.eq_bands {
            b.reset();
        }
        self.bass_shelf.reset();
        self.deesser_bpf.reset();
        self.gate_rms_sq = 0.0_f32;
        self.gate_is_open = false;
        self.gate_hold_left = 0;
        self.gate_gain = 0.0_f32;
        self.deess_sib_env = 0.0_f32;
        self.deess_full_env = 0.0_f32;
        self.deess_gain = 1.0_f32;
        self.comp_env = 0.0_f32;
        self.comp_gain = 1.0_f32;
    }

    pub fn sync_filters(&mut self, s: &MicDspSettings) {
        if (s.highpass_hz - self.cached_hp_hz).abs() > 0.1_f32 {
            self.hpf.set_highpass(self.sr, s.highpass_hz, 0.7071_f32);
            self.cached_hp_hz = s.highpass_hz;
        }
        for i in 0..10 {
            if (s.eq_gains_db[i] - self.cached_eq_db[i]).abs() > 0.02_f32 {
                self.eq_bands[i].set_peaking(
                    self.sr,
                    DEFAULT_EQ_BANDS[i].freq_hz,
                    s.eq_gains_db[i],
                    1.414_f32,
                );
                self.cached_eq_db[i] = s.eq_gains_db[i];
            }
        }
        if (s.bass_boost_db - self.cached_bass_db).abs() > 0.02_f32 {
            self.bass_shelf
                .set_lowshelf(self.sr, 110.0_f32, s.bass_boost_db, 0.9_f32);
            self.cached_bass_db = s.bass_boost_db;
        }
    }

    #[inline]
    pub fn process_sample(&mut self, raw: f32, s: &MicDspSettings) -> MicDspSample {
        if s.muted {
            self.gate_rms_sq *= 0.99_f32;
            return MicDspSample {
                output: 0.0_f32,
                fft_tap: 0.0_f32,
                det_db: -60.0_f32,
                gate_open: false,
                clipping: false,
            };
        }

        // 1. High-Pass (в bypass не режем, но RMS всё равно считаем для индикатора)
        let mut x = if s.bypass { raw } else { self.hpf.process(raw) };

        // Единый RMS-детектор (12 мс атака / 65 мс спад) -> 1:1 совпадает со шкалой Noise Gate
        let sq = x * x;
        let det_c = if sq > self.gate_rms_sq {
            coeff_from_ms(12.0_f32, self.sr)
        } else {
            coeff_from_ms(65.0_f32, self.sr)
        };
        self.gate_rms_sq = sq + det_c * (self.gate_rms_sq - sq);
        let det_db = (20.0_f32 * self.gate_rms_sq.max(1e-12_f32).sqrt().log10())
            .clamp(-60.0_f32, 0.0_f32);

        if s.bypass {
            let clean = raw.clamp(-0.98_f32, 0.98_f32);
            return MicDspSample {
                output: clean,
                fft_tap: clean,
                det_db,
                gate_open: true,
                clipping: false,
            };
        }

        // 2. Гистерезисный Noise Gate по RMS (Attack / Hold / Release)
        let gate_active = s.gate_enabled && s.ch_gate_enabled;
        if gate_active {
            let open_thresh = s.gate_threshold_db;
            let close_thresh = open_thresh - Self::GATE_HYSTERESIS_DB;

            if det_db >= open_thresh {
                self.gate_is_open = true;
                self.gate_hold_left = ((s.gate_hold_ms * 0.001_f32) * self.sr) as usize;
            } else if self.gate_is_open {
                if det_db >= close_thresh {
                    self.gate_hold_left = ((s.gate_hold_ms * 0.001_f32) * self.sr) as usize;
                } else if self.gate_hold_left > 0 {
                    self.gate_hold_left -= 1;
                } else {
                    self.gate_is_open = false;
                }
            }

            let target = if self.gate_is_open { 1.0_f32 } else { 0.0_f32 };
            let g_c = if target > self.gate_gain {
                coeff_from_ms(s.gate_attack_ms, self.sr)
            } else {
                coeff_from_ms(s.gate_release_ms, self.sr)
            };
            self.gate_gain = target + g_c * (self.gate_gain - target);
        } else {
            self.gate_is_open = true;
            self.gate_gain = 1.0_f32;
        }

        // 3. 10-полосный параметрический EQ + Bass Boost
        if s.ch_eq_enabled {
            for band in &mut self.eq_bands {
                x = band.process(x);
            }
            x = self.bass_shelf.process(x);
        }

        // 4. De-Esser (динамический вырез шипящих «с/ш/щ» вокруг 6.5 кГц)
        if s.deesser_amount > 0.5_f32 {
            let sib = self.deesser_bpf.process(x);
            let sib_abs = sib.abs();
            let full_abs = x.abs();

            let sc_att = coeff_from_ms(1.5_f32, self.sr);
            let sc_rel = coeff_from_ms(40.0_f32, self.sr);
            self.deess_sib_env = sib_abs
                + (if sib_abs > self.deess_sib_env { sc_att } else { sc_rel })
                    * (self.deess_sib_env - sib_abs);
            self.deess_full_env = full_abs
                + (if full_abs > self.deess_full_env { sc_att } else { sc_rel })
                    * (self.deess_full_env - full_abs);

            let amt = (s.deesser_amount / 100.0_f32).clamp(0.0_f32, 1.0_f32);
            let sib_db = 20.0_f32 * self.deess_sib_env.max(1e-6_f32).log10();
            let thresh_db = -18.0_f32 - amt * 26.0_f32;
            let ratio_sibilant = self.deess_sib_env / (self.deess_full_env + 1e-5_f32);

            let target_cut = if sib_db > thresh_db && ratio_sibilant > 0.16_f32 {
                let over = ((sib_db - thresh_db) / 12.0_f32).clamp(0.0_f32, 1.0_f32);
                (over * amt * 0.95_f32).clamp(0.0_f32, 0.95_f32)
            } else {
                0.0_f32
            };
            let target_keep = 1.0_f32 - target_cut;
            let k = if target_keep < self.deess_gain {
                coeff_from_ms(2.0_f32, self.sr)
            } else {
                coeff_from_ms(45.0_f32, self.sr)
            };
            self.deess_gain = target_keep + k * (self.deess_gain - target_keep);
            x -= (1.0_f32 - self.deess_gain) * sib;
        }

        let post_tone = x;
        let mut y = post_tone * self.gate_gain;

        // 5. Громкость + Динамика (CLEAN: Компрессор + Лимитер | OVERDRIVE: жёсткий Waveshaper)
        let max_db = if s.drive_mode.is_overdrive() {
            60.0_f32
        } else {
            24.0_f32
        };
        let gain_lin = 10.0_f32.powf(s.master_gain_db.clamp(-24.0_f32, max_db) / 20.0_f32);
        y *= gain_lin;

        let clipping: bool;
        match s.drive_mode {
            DriveMode::Clean => {
                if s.ch_comp_enabled {
                    let level = y.abs();
                    let c_c = if level > self.comp_env {
                        coeff_from_ms(6.0_f32, self.sr)
                    } else {
                        coeff_from_ms(95.0_f32, self.sr)
                    };
                    self.comp_env = level + c_c * (self.comp_env - level);
                    let env_db = 20.0_f32 * self.comp_env.max(1e-6_f32).log10();
                    let comp_thresh = -16.0_f32;
                    let ratio = 3.2_f32;
                    let target_gr_db = if env_db > comp_thresh {
                        -(env_db - comp_thresh) * (1.0_f32 - 1.0_f32 / ratio)
                    } else {
                        0.0_f32
                    };
                    let target_g = 10.0_f32.powf((target_gr_db + 2.0_f32) / 20.0_f32);
                    let smooth_g = coeff_from_ms(12.0_f32, self.sr);
                    self.comp_gain = target_g + smooth_g * (self.comp_gain - target_g);
                    y *= self.comp_gain;
                }

                let pre_lim = y;
                let k = 0.85_f32 + (s.drive_amount - 1.0_f32) * 0.16_f32;
                y = (y * k).tanh() * 0.94_f32;
                clipping = self.gate_is_open && pre_lim.abs() > 1.85_f32;
            }
            DriveMode::Overdrive => {
                let k = 1.6_f32 + (s.drive_amount - 1.0_f32) * 1.55_f32;
                let driven = (y * k).clamp(-40.0_f32, 40.0_f32);
                let shaped = driven.tanh() * 1.22_f32;
                clipping = self.gate_is_open && shaped.abs() > 0.95_f32;
                y = shaped.clamp(-0.98_f32, 0.98_f32);
            }
        }

        let fft_tap = if self.gate_is_open {
            y
        } else {
            (post_tone * 0.45_f32).clamp(-0.95_f32, 0.95_f32)
        };

        MicDspSample {
            output: y,
            fft_tap,
            det_db,
            gate_open: self.gate_is_open,
            clipping,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OutputDspSettings {
    pub enabled: bool,
    pub eq_gains_db: [f32; 10],
    pub master_gain_db: f32,
    pub bass_boost_db: f32,
    pub balance: f32,
    pub mono_sum: bool,
    pub compressor_enabled: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_makeup_db: f32,
}

impl Default for OutputDspSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            eq_gains_db: [0.0_f32; 10],
            master_gain_db: 0.0_f32,
            bass_boost_db: 2.0_f32,
            balance: 0.0_f32,
            mono_sum: false,
            compressor_enabled: true,
            comp_threshold_db: -16.0_f32,
            comp_ratio: 3.5_f32,
            comp_makeup_db: 2.0_f32,
        }
    }
}

pub struct OutputDspProcessor {
    sr: f32,
    eq_l: [Biquad; 10],
    eq_r: [Biquad; 10],
    bass_l: Biquad,
    bass_r: Biquad,
    cached_eq_db: [f32; 10],
    cached_bass_db: f32,
    comp_env: f32,
    comp_gain: f32,
}

impl OutputDspProcessor {
    pub fn new(sample_rate: u32) -> Self {
        Self {
            sr: (sample_rate.max(8_000)) as f32,
            eq_l: [Biquad::identity(); 10],
            eq_r: [Biquad::identity(); 10],
            bass_l: Biquad::identity(),
            bass_r: Biquad::identity(),
            cached_eq_db: [999.0_f32; 10],
            cached_bass_db: -999.0_f32,
            comp_env: 0.0_f32,
            comp_gain: 1.0_f32,
        }
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let new_sr = (sample_rate.max(8_000)) as f32;
        if (new_sr - self.sr).abs() > 1.0_f32 {
            self.sr = new_sr;
            self.reset();
            self.cached_eq_db = [999.0_f32; 10];
            self.cached_bass_db = -999.0_f32;
        }
    }

    pub fn reset(&mut self) {
        for i in 0..10 {
            self.eq_l[i].reset();
            self.eq_r[i].reset();
        }
        self.bass_l.reset();
        self.bass_r.reset();
        self.comp_env = 0.0_f32;
        self.comp_gain = 1.0_f32;
    }

    pub fn sync_filters(&mut self, s: &OutputDspSettings) {
        for i in 0..10 {
            if (s.eq_gains_db[i] - self.cached_eq_db[i]).abs() > 0.02_f32 {
                let f = DEFAULT_EQ_BANDS[i].freq_hz;
                self.eq_l[i].set_peaking(self.sr, f, s.eq_gains_db[i], 1.414_f32);
                self.eq_r[i].set_peaking(self.sr, f, s.eq_gains_db[i], 1.414_f32);
                self.cached_eq_db[i] = s.eq_gains_db[i];
            }
        }
        if (s.bass_boost_db - self.cached_bass_db).abs() > 0.02_f32 {
            self.bass_l
                .set_lowshelf(self.sr, 110.0_f32, s.bass_boost_db, 0.9_f32);
            self.bass_r
                .set_lowshelf(self.sr, 110.0_f32, s.bass_boost_db, 0.9_f32);
            self.cached_bass_db = s.bass_boost_db;
        }
    }

    #[inline]
    pub fn process_stereo(&mut self, in_l: f32, in_r: f32, s: &OutputDspSettings) -> (f32, f32) {
        if !s.enabled {
            return (in_l.clamp(-0.98_f32, 0.98_f32), in_r.clamp(-0.98_f32, 0.98_f32));
        }

        let mut l = in_l;
        let mut r = in_r;

        // 1. 10-полосный стерео EQ + Bass Boost
        for i in 0..10 {
            l = self.eq_l[i].process(l);
            r = self.eq_r[i].process(r);
        }
        l = self.bass_l.process(l);
        r = self.bass_r.process(r);

        // 2. Стерео-компрессор выхода (Threshold / Ratio / Makeup)
        if s.compressor_enabled {
            let level = l.abs().max(r.abs());
            let c_c = if level > self.comp_env {
                coeff_from_ms(8.0_f32, self.sr)
            } else {
                coeff_from_ms(120.0_f32, self.sr)
            };
            self.comp_env = level + c_c * (self.comp_env - level);
            let env_db = 20.0_f32 * self.comp_env.max(1e-6_f32).log10();
            let ratio = s.comp_ratio.clamp(1.0_f32, 12.0_f32);
            let gr_db = if env_db > s.comp_threshold_db {
                -(env_db - s.comp_threshold_db) * (1.0_f32 - 1.0_f32 / ratio)
            } else {
                0.0_f32
            };
            let target_g = 10.0_f32.powf((gr_db + s.comp_makeup_db) / 20.0_f32);
            let smooth_g = coeff_from_ms(10.0_f32, self.sr);
            self.comp_gain = target_g + smooth_g * (self.comp_gain - target_g);
            l *= self.comp_gain;
            r *= self.comp_gain;
        }

        // 3. Мастер-выход, Моно-суммирование, Баланс L/R и защитный лимитер наушников
        let gain = 10.0_f32.powf(s.master_gain_db.clamp(-24.0_f32, 12.0_f32) / 20.0_f32);
        l *= gain;
        r *= gain;

        if s.mono_sum {
            let m = (l + r) * 0.5_f32;
            l = m;
            r = m;
        } else {
            let bal = s.balance.clamp(-1.0_f32, 1.0_f32);
            if bal > 0.0_f32 {
                l *= 1.0_f32 - bal;
            } else if bal < 0.0_f32 {
                r *= 1.0_f32 + bal;
            }
        }

        ((l * 0.95_f32).tanh() * 0.96_f32, (r * 0.95_f32).tanh() * 0.96_f32)
    }
}