pub mod denoise;
pub mod processor;
pub mod voice_fx;

use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveMode {
    Clean,
    Overdrive,
}

impl DriveMode {
    pub fn is_overdrive(self) -> bool {
        matches!(self, Self::Overdrive)
    }

    pub fn toggle(self) -> Self {
        match self {
            Self::Clean => Self::Overdrive,
            Self::Overdrive => Self::Clean,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct EqBandSpec {
    pub freq_hz: f32,
    pub label: &'static str,
    pub gain_db: f32,
}

pub const DEFAULT_EQ_BANDS: [EqBandSpec; 10] = [
    EqBandSpec { freq_hz: 32.0_f32, label: "32", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 64.0_f32, label: "64", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 125.0_f32, label: "125", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 250.0_f32, label: "250", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 500.0_f32, label: "500", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 1000.0_f32, label: "1K", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 2000.0_f32, label: "2K", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 4000.0_f32, label: "4K", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 8000.0_f32, label: "8K", gain_db: 0.0_f32 },
    EqBandSpec { freq_hz: 16000.0_f32, label: "16K", gain_db: 0.0_f32 },
];

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LooperState {
    Idle,
    Recording { elapsed_sec: f32 },
    Playing { elapsed_sec: f32, duration_sec: f32 },
}

impl LooperState {
    pub const MAX_SECONDS: f32 = 10.0_f32;

    pub fn is_recording(self) -> bool {
        matches!(self, Self::Recording { .. })
    }

    pub fn is_playing(self) -> bool {
        matches!(self, Self::Playing { .. })
    }
}

#[derive(Debug, Clone)]
pub struct MicParams {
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
    pub drive_amount: f32,
    pub ai_denoise: bool,
}

impl Default for MicParams {
    fn default() -> Self {
        Self {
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
            drive_amount: 1.8_f32,
            ai_denoise: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFxPreset {
    Raw,
    Anon,
    Broadcast,
    Bass,
    Radio,
    Robot,
}

impl VoiceFxPreset {
    pub const ALL: [Self; 6] = [
        Self::Raw,
        Self::Anon,
        Self::Broadcast,
        Self::Bass,
        Self::Radio,
        Self::Robot,
    ];

    pub fn tag(self) -> &'static str {
        match self {
            Self::Raw => "RAW.",
            Self::Anon => "ANON.",
            Self::Broadcast => "BROADCAST.",
            Self::Bass => "BASS.",
            Self::Radio => "RADIO.",
            Self::Robot => "ROBOT.",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VoiceFxParams {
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
    pub active_preset: Option<VoiceFxPreset>,
}

impl Default for VoiceFxParams {
    fn default() -> Self {
        Self {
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
            active_preset: Some(VoiceFxPreset::Raw),
        }
    }
}

impl VoiceFxParams {
    pub fn apply_preset(&mut self, preset: VoiceFxPreset) {
        *self = Self::default();
        self.active_preset = Some(preset);
        match preset {
            VoiceFxPreset::Raw => {}
            VoiceFxPreset::Anon => {
                self.pitch_semitones = -4.5_f32;
                self.formant_shift = -5.5_f32;
                self.anonymizer_enabled = true;
                self.anonymizer_depth = 78.0_f32;
                self.anonymizer_jitter = 42.0_f32;
            }
            VoiceFxPreset::Broadcast => {
                self.pitch_semitones = -1.0_f32;
                self.formant_shift = -1.5_f32;
                self.dry_wet_pct = 85.0_f32;
            }
            VoiceFxPreset::Bass => {
                self.pitch_semitones = -6.0_f32;
                self.formant_shift = -4.0_f32;
                self.dry_wet_pct = 95.0_f32;
            }
            VoiceFxPreset::Radio => {
                self.radio_enabled = true;
                self.radio_drive = 72.0_f32;
                self.radio_static = 24.0_f32;
                self.bitcrush_enabled = true;
                self.bitcrush_bits = 8.0_f32;
                self.bitcrush_downsample = 3.0_f32;
            }
            VoiceFxPreset::Robot => {
                self.pitch_semitones = -2.0_f32;
                self.ring_mod_enabled = true;
                self.ring_mod_mix = 65.0_f32;
                self.ring_mod_hz = 135.0_f32;
                self.vocoder_enabled = true;
                self.vocoder_mix = 70.0_f32;
                self.vocoder_bands = 14.0_f32;
            }
        }
    }

    pub fn active_module_count(&self) -> usize {
        let mut c = 0usize;
        if self.pitch_semitones.abs() > 0.1_f32 || self.formant_shift.abs() > 0.1_f32 {
            c += 1;
        }
        if self.ring_mod_enabled {
            c += 1;
        }
        if self.vocoder_enabled {
            c += 1;
        }
        if self.radio_enabled {
            c += 1;
        }
        if self.anonymizer_enabled {
            c += 1;
        }
        if self.bitcrush_enabled {
            c += 1;
        }
        c
    }
}

#[derive(Debug, Clone)]
pub struct MockSignalGenerator {
    time_sec: f32,
    pub spectrum: [f32; 10],
    pub input_db: f32,
    pub peak_db: f32,
    pub gate_open: bool,
    pub hard_clipping: bool,
    pub instant_sample: f32,
    pub denoise_reduction_db: f32,
    pub blink_on: bool,
}

impl Default for MockSignalGenerator {
    fn default() -> Self {
        Self {
            time_sec: 0.0_f32,
            spectrum: [0.0_f32; 10],
            input_db: -60.0_f32,
            peak_db: -60.0_f32,
            gate_open: false,
            hard_clipping: false,
            instant_sample: 0.0_f32,
            denoise_reduction_db: 0.0_f32,
            blink_on: true,
        }
    }
}

impl MockSignalGenerator {
    fn update_looper_clock(&mut self, dt: f32, looper: &mut LooperState) {
        self.time_sec += dt;
        self.blink_on = ((self.time_sec * 2.5_f32) as u32) % 2 == 0;

        match looper {
            LooperState::Idle => {}
            LooperState::Recording { elapsed_sec } => {
                *elapsed_sec += dt;
                if *elapsed_sec >= LooperState::MAX_SECONDS {
                    *looper = LooperState::Playing {
                        elapsed_sec: 0.0_f32,
                        duration_sec: LooperState::MAX_SECONDS,
                    };
                }
            }
            LooperState::Playing {
                elapsed_sec,
                duration_sec,
            } => {
                *elapsed_sec += dt;
                if *elapsed_sec >= *duration_sec && *duration_sec > 0.1_f32 {
                    *elapsed_sec %= *duration_sec;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step_live(
        &mut self,
        dt: f32,
        live_db: f32,
        live_peak_db: f32,
        live_spectrum: &[f32; 10],
        live_sample: f32,
        live_gate_open: bool,
        live_clipping: bool,
        live_denoise_db: f32,
        looper: &mut LooperState,
    ) {
        self.update_looper_clock(dt, looper);

        self.input_db = live_db.clamp(-60.0_f32, 0.0_f32);
        self.peak_db = live_peak_db.clamp(-60.0_f32, 0.0_f32);
        self.gate_open = live_gate_open;
        self.hard_clipping = live_clipping;
        self.spectrum = *live_spectrum;
        self.instant_sample = live_sample.clamp(-1.0_f32, 1.0_f32);
        self.denoise_reduction_db = live_denoise_db.clamp(0.0_f32, 36.0_f32);
    }

    pub fn step(
        &mut self,
        dt: f32,
        params: &MicParams,
        voice_fx: &VoiceFxParams,
        mode: DriveMode,
        bypass: bool,
        looper: &mut LooperState,
    ) {
        self.update_looper_clock(dt, looper);

        let t = self.time_sec;
        let phrase = (t * 0.72_f32).sin() * 0.5_f32 + (t * 1.41_f32).cos() * 0.5_f32;
        let syllable = ((t * 5.8_f32).sin() * 0.6_f32 + (t * 9.3_f32).cos() * 0.4_f32).abs();
        let speech_env = if looper.is_playing() {
            (0.45_f32 + 0.55_f32 * ((t * 4.4_f32).sin().abs())).clamp(0.0_f32, 1.0_f32)
        } else if phrase > -0.18_f32 {
            ((phrase + 0.18_f32) * 0.85_f32 * (0.35_f32 + 0.65_f32 * syllable))
                .clamp(0.0_f32, 1.0_f32)
        } else {
            0.0_f32
        };

        let raw_noise = 0.06_f32 + 0.025_f32 * ((t * 23.0_f32).sin() * (t * 37.0_f32).cos()).abs();
        let noise_floor = if !bypass && params.ai_denoise {
            self.denoise_reduction_db = 14.5_f32 + 2.5_f32 * (t * 3.1_f32).sin().abs();
            raw_noise * 0.12_f32
        } else {
            self.denoise_reduction_db = 0.0_f32;
            raw_noise
        };

        let raw_amp = (speech_env * 0.82_f32 + noise_floor).clamp(0.001_f32, 1.0_f32);
        let raw_db = (20.0_f32 * raw_amp.log10()).clamp(-60.0_f32, 0.0_f32);

        let smooth = if raw_db > self.input_db { 0.42_f32 } else { 0.14_f32 };
        self.input_db += (raw_db - self.input_db) * smooth;
        if self.input_db >= self.peak_db {
            self.peak_db = self.input_db;
        } else {
            self.peak_db = (self.peak_db - 14.0_f32 * dt).max(self.input_db);
        }

        self.gate_open = bypass || !params.gate_enabled || self.input_db >= params.gate_threshold_db;

        let gain_mult = if bypass {
            1.0_f32
        } else {
            let eff_db = if mode.is_overdrive() {
                params.master_gain_db.clamp(-24.0_f32, 60.0_f32)
            } else {
                params.master_gain_db.clamp(-24.0_f32, 24.0_f32)
            };
            10.0_f32.powf(eff_db / 36.0_f32)
        };

        let vocal_weights: [f32; 10] = [
            0.22_f32, 0.40_f32, 0.68_f32, 0.88_f32, 0.95_f32, 0.86_f32, 0.74_f32, 0.56_f32,
            0.44_f32, 0.28_f32,
        ];

        let spectral_tilt = (voice_fx.pitch_semitones + voice_fx.formant_shift) / 24.0_f32;
        let fx_wet = voice_fx.dry_wet_pct / 100.0_f32;

        let mut max_band = 0.0_f32;
        for i in 0..10 {
            let fi = i as f32;
            let flutter = 0.72_f32
                + 0.28_f32 * ((t * (3.7_f32 + fi * 1.13_f32) + fi * 0.9_f32).sin()).abs();

            let mut target = if self.gate_open {
                raw_amp * vocal_weights[i] * flutter * gain_mult
            } else {
                noise_floor * 0.45_f32 * flutter
            };

            if !bypass {
                let eq_scale = 10.0_f32.powf(params.eq_gains_db[i] / 26.0_f32);
                target *= eq_scale;

                if i <= 2 {
                    let bass_w = 1.0_f32 - (fi * 0.28_f32);
                    target *= 1.0_f32 + (params.bass_boost_db / 18.0_f32) * bass_w * 0.85_f32;
                }

                if DEFAULT_EQ_BANDS[i].freq_hz < params.highpass_hz {
                    target *= 0.28_f32;
                }

                if i == 7 || i == 8 {
                    target *= 1.0_f32 - (params.deesser_amount / 100.0_f32) * 0.48_f32;
                }

                let band_pos = (fi - 4.5_f32) / 4.5_f32;
                target *= (1.0_f32 + spectral_tilt * band_pos * 0.42_f32 * fx_wet)
                    .clamp(0.45_f32, 1.55_f32);
                if voice_fx.radio_enabled && (i < 3 || i > 7) {
                    target *= 0.35_f32;
                }
                if voice_fx.bitcrush_enabled && i >= 6 {
                    target *= 1.0_f32 + (16.0_f32 - voice_fx.bitcrush_bits) * 0.03_f32 * fx_wet;
                }

                if mode.is_overdrive() {
                    target *= 1.0_f32 + (params.drive_amount - 1.0_f32) * 0.16_f32;
                }
            }

            let clamped = target.clamp(0.0_f32, 1.35_f32);
            let k = if clamped > self.spectrum[i] { 0.45_f32 } else { 0.18_f32 };
            self.spectrum[i] += (clamped - self.spectrum[i]) * k;
            if self.spectrum[i] > max_band {
                max_band = self.spectrum[i];
            }
        }

        let mut carrier =
            (t * TAU * 1.65_f32).sin() * 0.65_f32 + (t * TAU * 3.1_f32).cos() * 0.35_f32;
        if !bypass && voice_fx.ring_mod_enabled {
            let rm = (t * TAU * (voice_fx.ring_mod_hz / 40.0_f32)).sin();
            carrier = carrier * (1.0_f32 - 0.5_f32 * (voice_fx.ring_mod_mix / 100.0_f32))
                + carrier * rm * 0.5_f32;
        }
        let active_amp = if self.gate_open {
            (raw_amp * gain_mult * 0.95_f32).clamp(0.0_f32, 1.0_f32)
        } else {
            0.03_f32
        };
        let mut sample = (carrier * active_amp).clamp(-1.0_f32, 1.0_f32);
        if !bypass && voice_fx.bitcrush_enabled {
            let levels = 2.0_f32.powf(voice_fx.bitcrush_bits.clamp(2.0_f32, 12.0_f32) * 0.5_f32);
            sample = (sample * levels).round() / levels;
        }
        self.instant_sample = sample;

        self.hard_clipping = !bypass
            && self.gate_open
            && ((mode.is_overdrive() && (max_band > 0.92_f32 || params.master_gain_db > 28.0_f32))
                || max_band > 1.18_f32);
    }
}

pub fn eval_waveshaper(x: f32, drive: f32, mode: DriveMode) -> f32 {
    let x = x.clamp(-1.0_f32, 1.0_f32);
    match mode {
        DriveMode::Clean => {
            let k = 0.85_f32 + (drive - 1.0_f32) * 0.22_f32;
            (x * k).tanh() * 0.92_f32
        }
        DriveMode::Overdrive => {
            let k = 1.6_f32 + (drive - 1.0_f32) * 1.55_f32;
            let shaped = (x * k).tanh() * 1.18_f32;
            shaped.clamp(-0.98_f32, 0.98_f32)
        }
    }
}