use std::collections::VecDeque;

use nnnoiseless::DenoiseState;

use crate::processor::{coeff_from_ms, Biquad};

const RNNOISE_SR: f64 = 48_000.0_f64;
const RNNOISE_SR_F32: f32 = 48_000.0_f32;
const FRAME_SIZE: usize = DenoiseState::FRAME_SIZE;
const PCM_SCALE: f32 = 32767.0_f32;

// Пороги VAD-давителя неречевых звуков (гистерезис + удержание 220 мс)
const VAD_OPEN_THRESH: f32 = 0.42_f32;
const VAD_KEEP_THRESH: f32 = 0.22_f32;
const VAD_HOLD_FRAMES: u32 = 22;
const VAD_FLOOR_GAIN: f32 = 0.02_f32; // -34 dB доп. подавления на неречевых звуках

pub struct AiDenoiser {
    sr: u32,
    state: Box<DenoiseState<'static>>,
    pre_hpf: Biquad,
    in_frame: [f32; FRAME_SIZE],
    out_frame: [f32; FRAME_SIZE],
    in_len: usize,
    in_phase: f64,
    in_prev: f32,
    out_fifo: VecDeque<f32>,
    out_phase: f64,
    out_prev: f32,
    out_curr: f32,
    was_enabled: bool,
    vad_open: bool,
    vad_hold_left: u32,
    vad_gain: f32,
    pub reduction_db: f32,
    pub vad_prob: f32,
}

impl AiDenoiser {
    pub fn new(sample_rate: u32) -> Self {
        let mut pre_hpf = Biquad::identity();
        pre_hpf.set_highpass(RNNOISE_SR_F32, 80.0_f32, 0.7071_f32);

        let mut d = Self {
            sr: sample_rate.max(8_000),
            state: DenoiseState::new(),
            pre_hpf,
            in_frame: [0.0_f32; FRAME_SIZE],
            out_frame: [0.0_f32; FRAME_SIZE],
            in_len: 0,
            in_phase: 0.0_f64,
            in_prev: 0.0_f32,
            out_fifo: VecDeque::with_capacity(FRAME_SIZE * 3),
            out_phase: 0.0_f64,
            out_prev: 0.0_f32,
            out_curr: 0.0_f32,
            was_enabled: false,
            vad_open: false,
            vad_hold_left: 0,
            vad_gain: VAD_FLOOR_GAIN,
            reduction_db: 0.0_f32,
            vad_prob: 0.0_f32,
        };
        d.reset();
        d
    }

    pub fn set_sample_rate(&mut self, sample_rate: u32) {
        let next_sr = sample_rate.max(8_000);
        if next_sr != self.sr {
            self.sr = next_sr;
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.state = DenoiseState::new();
        self.pre_hpf.reset();
        self.pre_hpf
            .set_highpass(RNNOISE_SR_F32, 80.0_f32, 0.7071_f32);
        self.in_frame.fill(0.0_f32);
        self.out_frame.fill(0.0_f32);
        self.in_len = 0;
        self.in_phase = 0.0_f64;
        self.in_prev = 0.0_f32;
        self.out_fifo.clear();
        let prefill = if self.sr == 48_000 {
            FRAME_SIZE
        } else {
            FRAME_SIZE + 32
        };
        self.out_fifo.resize(prefill, 0.0_f32);
        self.out_phase = 0.0_f64;
        self.out_prev = 0.0_f32;
        self.out_curr = 0.0_f32;
        self.vad_open = false;
        self.vad_hold_left = 0;
        self.vad_gain = VAD_FLOOR_GAIN;
        self.reduction_db = 0.0_f32;
        self.vad_prob = 0.0_f32;
    }

    #[inline]
    fn push_48k_sample(&mut self, s: f32) {
        // Pre-HPF 80 Гц срезает суб-гул ударов по столу до нейросети
        let filtered = self.pre_hpf.process(s);
        self.in_frame[self.in_len] = filtered.clamp(-1.0_f32, 1.0_f32) * PCM_SCALE;
        self.in_len += 1;

        if self.in_len == FRAME_SIZE {
            self.in_len = 0;
            let vad = self
                .state
                .process_frame(&mut self.out_frame[..], &self.in_frame[..])
                .clamp(0.0_f32, 1.0_f32);
            self.vad_prob = self.vad_prob * 0.65_f32 + vad * 0.35_f32;

            // Гистерезис VAD с удержанием 220 мс (сохраняет окончания и мягкие согласные)
            if vad >= VAD_OPEN_THRESH {
                self.vad_open = true;
                self.vad_hold_left = VAD_HOLD_FRAMES;
            } else if self.vad_open {
                if vad >= VAD_KEEP_THRESH {
                    self.vad_hold_left = VAD_HOLD_FRAMES;
                } else if self.vad_hold_left > 0 {
                    self.vad_hold_left -= 1;
                } else {
                    self.vad_open = false;
                }
            }

            let target_gain = if self.vad_open { 1.0_f32 } else { VAD_FLOOR_GAIN };
            let gain_coeff = if target_gain > self.vad_gain {
                coeff_from_ms(4.0_f32, RNNOISE_SR_F32)
            } else {
                coeff_from_ms(85.0_f32, RNNOISE_SR_F32)
            };

            let mut in_sq = 0.0_f32;
            let mut out_sq = 0.0_f32;
            for i in 0..FRAME_SIZE {
                self.vad_gain = target_gain + gain_coeff * (self.vad_gain - target_gain);
                let x = self.in_frame[i];
                let y = self.out_frame[i] * self.vad_gain;
                in_sq += x * x;
                out_sq += y * y;
                self.out_fifo
                    .push_back((y / PCM_SCALE).clamp(-1.0_f32, 1.0_f32));
            }

            let in_rms = (in_sq / (FRAME_SIZE as f32)).sqrt();
            let out_rms = (out_sq / (FRAME_SIZE as f32)).sqrt();
            if in_rms > 12.0_f32 {
                let inst_red = (20.0_f32 * (in_rms / out_rms.max(1.0_f32)).log10())
                    .clamp(0.0_f32, 36.0_f32);
                let k = if inst_red > self.reduction_db {
                    0.38_f32
                } else {
                    0.16_f32
                };
                self.reduction_db += (inst_red - self.reduction_db) * k;
            } else {
                self.reduction_db *= 0.85_f32;
            }

            let max_fifo = FRAME_SIZE * 3;
            while self.out_fifo.len() > max_fifo {
                let _ = self.out_fifo.pop_front();
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, raw: f32, enabled: bool) -> f32 {
        if !enabled {
            if self.was_enabled {
                self.was_enabled = false;
                self.reduction_db = 0.0_f32;
                self.vad_prob = 0.0_f32;
            }
            return raw;
        }

        if !self.was_enabled {
            self.reset();
            self.was_enabled = true;
        }

        if self.sr == 48_000 {
            self.push_48k_sample(raw);
            return self.out_fifo.pop_front().unwrap_or(0.0_f32);
        }

        let sr_f = self.sr as f64;
        let inv_ratio = sr_f / RNNOISE_SR;
        while self.in_phase < 1.0_f64 {
            let t = self.in_phase as f32;
            let s48 = self.in_prev + (raw - self.in_prev) * t;
            self.push_48k_sample(s48);
            self.in_phase += inv_ratio;
        }
        self.in_phase -= 1.0_f64;
        self.in_prev = raw;

        let ratio = RNNOISE_SR / sr_f;
        while self.out_phase >= 1.0_f64 {
            self.out_prev = self.out_curr;
            self.out_curr = self.out_fifo.pop_front().unwrap_or(self.out_prev);
            self.out_phase -= 1.0_f64;
        }
        let t = self.out_phase as f32;
        let out = self.out_prev + (self.out_curr - self.out_prev) * t;
        self.out_phase += ratio;
        out
    }
}